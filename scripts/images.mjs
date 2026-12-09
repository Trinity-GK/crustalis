// Builds the site's two Docker images on this machine and pushes them to a registry, so a server
// pulls them instead of compiling Rust (minutes, and more memory than a small server has):
//
//   npm run images:push                                  ghcr.io/<owner>/<repo>, tagged from git
//   npm run images:push -- ghcr.io/acme/site --tag v1.2.0
//   npm run images:push -- --no-push                     build only
//
// The images are this checkout as it is: its modules and its own code. They are `<name>:<tag>` (the
// app: site, admin, worker, scheduler, migrations) and `<name>-ssr:<tag>` (server rendering), each
// also tagged `latest`. Pushing to GitHub needs a token that may write packages:
//   gh auth refresh -s write:packages
//   gh auth token | docker login ghcr.io -u <your GitHub login> --password-stdin

import { execFileSync, spawnSync } from 'node:child_process';

const args = process.argv.slice(2);
const option = (name) => {
    const at = args.indexOf(`--${name}`);
    return at === -1 ? undefined : args[at + 1];
};
const valued = new Set(['--tag', '--platform']);
const positional = args.filter((arg, index) => !arg.startsWith('--') && !valued.has(args[index - 1]));
const push = !args.includes('--no-push');

const name = (positional[0] ?? fromOrigin()).toLowerCase();
const tag = option('tag') ?? git('describe', '--tags', '--always', '--dirty');
// Servers run x86-64; building for it on an ARM machine works too, only slower.
const platform = option('platform') ?? 'linux/amd64';

if (git('status', '--porcelain').trim() !== '') {
    console.warn('Note: uncommitted changes go into the images, and the tag ends in -dirty.');
}

build(name, ['--target', 'runtime', '.']);
build(`${name}-ssr`, ['--file', 'docker/ssr.Dockerfile', '.']);

console.log(
    push
        ? `\nPushed ${name}:${tag} and ${name}-ssr:${tag} (also :latest). See docs/deployment.md#prebuilt-images.`
        : `\nBuilt ${name}:${tag} and ${name}-ssr:${tag} (also :latest).`,
);

function build(image, buildArgs) {
    const tags = [`${image}:${tag}`, `${image}:latest`].flatMap((t) => ['--tag', t]);
    const output = push ? ['--push'] : ['--load'];
    console.log(`\n=== ${image}:${tag} ===`);
    const result = spawnSync('docker', ['buildx', 'build', '--platform', platform, ...tags, ...output, ...buildArgs], {
        stdio: 'inherit',
    });
    if (result.status !== 0) {
        const login = name.startsWith('ghcr.io/')
            ? '\nIf the push was refused: gh auth refresh -s write:packages, then\n' +
              'gh auth token | docker login ghcr.io -u <your GitHub login> --password-stdin'
            : '';
        console.error(`\nBuilding or pushing ${image} failed.${login}`);
        process.exit(1);
    }
}

/** ghcr.io/<owner>/<repo> from the `origin` remote, when that's on GitHub. */
function fromOrigin() {
    const url = spawnSync('git', ['remote', 'get-url', 'origin'], { encoding: 'utf8' }).stdout.trim();
    const github = /github\.com[:/]([^/]+)\/(.+?)(?:\.git)?$/.exec(url);
    if (!github) {
        console.error('Give the image name, such as ghcr.io/acme/site: origin is not on GitHub.');
        process.exit(1);
    }
    return `ghcr.io/${github[1]}/${github[2]}`;
}

function git(...gitArgs) {
    return execFileSync('git', gitArgs, { encoding: 'utf8' }).trim();
}
