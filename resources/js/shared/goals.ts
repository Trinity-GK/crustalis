// Goals a visitor reaches on the site, for whoever counts them (analytics, experiments): a click
// on anything with `data-goal="name"` or on a link (its address), and whatever a page reports with
// `reach`, such as a form sent (`form:<slug>`). Nothing is sent from here.

type Listener = (goal: string) => void;

const listeners = new Set<Listener>();
let watching = false;

export function reach(goal: string): void {
    for (const listener of listeners) {
        listener(goal);
    }
}

function clicked(event: MouseEvent): void {
    const target = event.target instanceof Element ? event.target : null;
    const named = target?.closest('[data-goal]')?.getAttribute('data-goal')?.trim();
    if (named) {
        reach(named);
        return;
    }
    const link = target?.closest('a[href]');
    if (link instanceof HTMLAnchorElement) {
        reach(link.href);
    }
}

/** Calls `listener` with each goal reached until the returned function is called. */
export function onGoal(listener: Listener): VoidFunction {
    if (!watching && typeof document !== 'undefined') {
        watching = true;
        document.addEventListener('click', clicked, { capture: true });
    }
    listeners.add(listener);

    return () => listeners.delete(listener);
}

/**
 * Whether `reached` is `goal`: a name or `form:<slug>` exactly, and a link's address once both are
 * made absolute, so `/pricing` matches a click on `https://example.com/pricing`.
 */
export function matches(goal: string, reached: string): boolean {
    if (goal === reached) {
        return true;
    }
    if (!goal.startsWith('/') && !/^https?:\/\//.test(goal)) {
        return false;
    }
    try {
        return new URL(goal, location.origin).href === new URL(reached, location.origin).href;
    } catch {
        return false;
    }
}
