//! The bounce mailbox, for email sent over SMTP, which has no webhooks: an IMAP mailbox (over TLS)
//! that receives the delivery reports (RFC 3464) and spam complaints (RFC 5965) mail servers send
//! back. `email:bounces` reads the unread ones every 10 minutes, records what they report, and
//! marks them read. Only the few IMAP commands this needs are spoken.

use std::sync::Arc;
use std::time::Duration;

use laravel::console::{Console, command};
use laravel::model::update;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};

use crate::bounces::{self, Bounce, Severity};
use crate::models::BounceSettings;

/// Reports read in one run at most; the rest wait for the next.
const PER_RUN: usize = 200;
/// The longest a report may be; a delivery report with the original message attached is far smaller.
const LARGEST: usize = 2 * 1024 * 1024;

/// `email:bounces`: reads the bounce mailbox, when one is set up.
#[command("email:bounces")]
pub async fn run(console: &mut Console) -> laravel::Result<()> {
    let Some(mut settings) = BounceSettings::current().await? else {
        return Ok(());
    };
    if settings.mailbox_host.trim().is_empty() {
        return Ok(());
    }

    let result = tokio::time::timeout(Duration::from_secs(120), read(&settings)).await;
    let result = result.unwrap_or_else(|_| Err(laravel::Error::msg("The mailbox didn't answer in time")));
    cms_kernel::support::sites::leave();
    let error = result
        .as_ref()
        .err()
        .map(|error| error.to_string().chars().take(250).collect::<String>());
    update!(settings {
        mailbox_checked_at: Some(laravel::now().timestamp()),
        mailbox_error: error,
    })
    .await?;

    let found = result?;
    if found > 0 {
        console.info(format!("Recorded {found} bounce report(s) from the bounce mailbox."));
    }
    Ok(())
}

async fn read(settings: &BounceSettings) -> laravel::Result<usize> {
    let host = settings.mailbox_host.trim().to_owned();
    let port = u16::try_from(settings.mailbox_port).unwrap_or(993);
    // The name is checked when it's saved; connecting to its public addresses only means one
    // re-pointed since can't reach a service inside.
    let tcp = match laravel::config().app.env.is_local() {
        true => TcpStream::connect((host.as_str(), port)).await?,
        false => {
            TcpStream::connect(&cms_kernel::support::public_urls::public_addresses(&host, port).await?[..]).await?
        }
    };

    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    // ring, as the SMTP mailer uses; post-quantum key exchange doesn't matter for reading reports.
    #[allow(deprecated)]
    let provider = Arc::new(tokio_rustls::rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|error| laravel::Error::msg(error.to_string()))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(host).map_err(|error| laravel::Error::msg(error.to_string()))?;
    let stream = TlsConnector::from(Arc::new(config)).connect(name, tcp).await?;

    let reports = fetch(
        stream,
        settings.mailbox_username.trim(),
        &settings.mailbox_password_text(),
    )
    .await?;
    let mut found = 0;
    for report in reports {
        if let Some(bounce) = report_in(&report) {
            bounces::record(&bounce, "mailbox").await?;
            found += 1;
        }
    }
    Ok(found)
}

/// Signs in, takes the unread messages from the inbox and marks them read.
pub async fn fetch<S>(stream: S, username: &str, password: &str) -> laravel::Result<Vec<String>>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut imap = Imap {
        stream: BufReader::new(stream),
        tag: 0,
    };
    let greeting = imap.line().await?;
    if !greeting.starts_with("* OK") {
        return Err(laravel::Error::msg("The mailbox didn't greet as an IMAP server"));
    }
    imap.command(&format!("LOGIN {} {}", quoted(username), quoted(password)))
        .await
        .map_err(|_| laravel::Error::msg("The mailbox refused the user name or password"))?;
    imap.command("SELECT INBOX").await?;

    let found = imap.command("UID SEARCH UNSEEN").await?;
    let uids: Vec<u64> = found
        .iter()
        .filter_map(|(line, _)| line.strip_prefix("* SEARCH"))
        .flat_map(|ids| ids.split_whitespace().filter_map(|id| id.parse().ok()))
        .take(PER_RUN)
        .collect();

    let mut messages = Vec::new();
    for uid in uids {
        let fetched = imap.command(&format!("UID FETCH {uid} BODY.PEEK[]")).await?;
        if let Some(body) = fetched.into_iter().flat_map(|(_, literals)| literals).next() {
            messages.push(String::from_utf8_lossy(&body).into_owned());
        }
        imap.command(&format!("UID STORE {uid} +FLAGS.SILENT (\\Seen)")).await?;
    }
    let _ = imap.command("LOGOUT").await;

    Ok(messages)
}

fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

struct Imap<S> {
    stream: BufReader<S>,
    tag: u32,
}

impl<S: AsyncRead + AsyncWrite + Unpin> Imap<S> {
    /// Sends a command and reads up to its tagged answer: each untagged line with the literals in it.
    async fn command(&mut self, command: &str) -> laravel::Result<Vec<(String, Vec<Vec<u8>>)>> {
        self.tag += 1;
        let tag = format!("a{}", self.tag);
        self.stream
            .get_mut()
            .write_all(format!("{tag} {command}\r\n").as_bytes())
            .await?;
        self.stream.get_mut().flush().await?;

        let mut untagged = Vec::new();
        loop {
            let mut line = self.line().await?;
            let mut literals = Vec::new();
            while let Some(size) = literal_size(&line) {
                if size > LARGEST {
                    return Err(laravel::Error::msg("A message in the mailbox is too large"));
                }
                let mut literal = vec![0; size];
                self.stream.read_exact(&mut literal).await?;
                literals.push(literal);
                line.push_str(&self.line().await?);
            }
            if let Some(status) = line.strip_prefix(&format!("{tag} ")) {
                return match status.starts_with("OK") {
                    true => Ok(untagged),
                    false => Err(laravel::Error::msg(format!("The mailbox answered: {status}"))),
                };
            }
            untagged.push((line, literals));
        }
    }

    async fn line(&mut self) -> laravel::Result<String> {
        let mut line = Vec::new();
        let read = (&mut self.stream).take(64 * 1024).read_until(b'\n', &mut line).await?;
        if read == 0 {
            return Err(laravel::Error::msg("The mailbox closed the connection"));
        }
        Ok(String::from_utf8_lossy(&line).trim_end_matches(['\r', '\n']).to_owned())
    }
}

/// The size of the literal (`{123}`) a line ends with.
fn literal_size(line: &str) -> Option<usize> {
    let open = line.rfind('{')?;
    line.strip_suffix('}')?[open + 1..].parse().ok()
}

/// What a delivery report or a spam complaint says, if the message is one.
pub fn report_in(message: &str) -> Option<Bounce> {
    let field = |name: &str| {
        message.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.trim().eq_ignore_ascii_case(name).then(|| value.trim().to_owned())
        })
    };
    let address = |value: String| {
        let address = value.rsplit(';').next().unwrap_or_default().trim();
        address.trim_start_matches('<').trim_end_matches('>').to_owned()
    };
    // The report's own Message-ID comes first; the last is the bounced email's, as we sent it.
    let message_id = message
        .lines()
        .rev()
        .find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.trim()
                .eq_ignore_ascii_case("message-id")
                .then(|| value.trim().to_owned())
        })
        .map(|id| {
            let id = id.trim_start_matches('<').trim_end_matches('>');
            id.split('@').next().unwrap_or(id).to_owned()
        });

    let (recipient, severity) = if field("Feedback-Type").is_some_and(|kind| kind.eq_ignore_ascii_case("abuse")) {
        (field("Original-Rcpt-To")?, Severity::Complaint)
    } else {
        let action = field("Action").unwrap_or_default().to_ascii_lowercase();
        let status = field("Status").unwrap_or_default();
        let severity = match (action.as_str(), status.chars().next()) {
            ("delayed" | "delivered" | "relayed" | "expanded", _) => return None,
            (_, Some('5')) => Severity::Hard,
            ("failed", Some('4')) => Severity::Soft,
            ("failed", _) => Severity::Hard,
            _ => return None,
        };
        (
            field("Final-Recipient").or_else(|| field("Original-Recipient"))?,
            severity,
        )
    };

    let address = address(recipient);
    crate::is_email(&address).then_some(Bounce {
        address,
        message_id,
        severity,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPORT: &str = "From: MAILER-DAEMON@mx.example.com\r\nMessage-ID: <report-1@mx.example.com>\r\nContent-Type: multipart/report; report-type=delivery-status; boundary=\"b\"\r\n\r\n--b\r\nContent-Type: text/plain\r\n\r\nYour message couldn't be delivered.\r\n--b\r\nContent-Type: message/delivery-status\r\n\r\nReporting-MTA: dns; mx.example.com\r\n\r\nFinal-Recipient: rfc822; Ada@Example.org\r\nAction: failed\r\nStatus: 5.1.1\r\n\r\n--b\r\nContent-Type: text/rfc822-headers\r\n\r\nMessage-ID: <abc123@mail.example.com>\r\nSubject: Hello\r\n--b--\r\n";

    #[test]
    fn email_reads_a_delivery_report() {
        assert_eq!(
            report_in(REPORT),
            Some(Bounce {
                address: "Ada@Example.org".to_owned(),
                message_id: Some("abc123".to_owned()),
                severity: Severity::Hard,
            })
        );
        let delayed = REPORT
            .replace("Action: failed", "Action: delayed")
            .replace("5.1.1", "4.4.1");
        assert_eq!(report_in(&delayed), None);
        let full = REPORT.replace("5.1.1", "4.2.2");
        assert_eq!(report_in(&full).map(|bounce| bounce.severity), Some(Severity::Soft));
        assert_eq!(report_in("Subject: Out of office\r\n\r\nBack Monday."), None);
    }

    #[test]
    fn email_reads_a_spam_complaint() {
        let complaint = "Content-Type: multipart/report; report-type=feedback-report\r\n\r\nFeedback-Type: abuse\r\nOriginal-Rcpt-To: <ada@example.org>\r\n";
        assert_eq!(
            report_in(complaint).map(|bounce| (bounce.address, bounce.severity)),
            Some(("ada@example.org".to_owned(), Severity::Complaint))
        );
    }

    #[tokio::test]
    async fn email_reads_unread_messages_and_marks_them_read() {
        let (client, server) = tokio::io::duplex(64 * 1024);
        let mailbox = tokio::spawn(async move {
            let mut server = BufReader::new(server);
            let mut said = Vec::new();
            server.get_mut().write_all(b"* OK IMAP ready\r\n").await.unwrap();
            loop {
                let mut line = String::new();
                if server.read_line(&mut line).await.unwrap() == 0 {
                    break;
                }
                let (tag, command) = line.trim_end().split_once(' ').unwrap();
                said.push(command.to_owned());
                let answer = match command {
                    c if c.starts_with("UID SEARCH") => "* SEARCH 7\r\n".to_owned(),
                    c if c.starts_with("UID FETCH 7") => {
                        format!("* 1 FETCH (UID 7 BODY[] {{{}}}\r\n{REPORT})\r\n", REPORT.len())
                    }
                    _ => String::new(),
                };
                let done = command == "LOGOUT";
                server
                    .get_mut()
                    .write_all(format!("{answer}{tag} OK done\r\n").as_bytes())
                    .await
                    .unwrap();
                if done {
                    break;
                }
            }
            said
        });

        let messages = fetch(client, "bounces@example.com", "pa\"ss").await.unwrap();

        assert_eq!(messages, vec![REPORT.to_owned()]);
        assert_eq!(
            mailbox.await.unwrap(),
            vec![
                "LOGIN \"bounces@example.com\" \"pa\\\"ss\"",
                "SELECT INBOX",
                "UID SEARCH UNSEEN",
                "UID FETCH 7 BODY.PEEK[]",
                "UID STORE 7 +FLAGS.SILENT (\\Seen)",
                "LOGOUT",
            ]
        );
    }
}
