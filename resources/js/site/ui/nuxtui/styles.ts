// Nuxt UI kit: the shared menu, sheet, card and alert parts in Nuxt UI's look (its tokens: bg-default,
// text-muted, ring-default…), which kit.css maps onto the site's palette.
export const styles = {
    cardHeader: 'grid auto-rows-min gap-1 px-4 sm:px-6 has-data-[slot=card-action]:grid-cols-[1fr_auto]',
    cardTitle: 'text-highlighted font-semibold',
    cardDescription: 'text-muted text-sm',
    cardContent: 'px-4 sm:px-6',
    cardFooter: 'flex items-center px-4 sm:px-6',
    cardAction: 'col-start-2 row-span-2 row-start-1 self-start justify-self-end',
    alertTitle: 'col-start-2 text-sm font-medium',
    alertDescription: 'col-start-2 text-sm opacity-90',
    label: 'text-default flex items-center gap-2 text-sm font-medium select-none',
    menuContent:
        'bg-default ring-default z-50 max-h-(--reka-dropdown-menu-content-available-height) min-w-32 origin-(--reka-dropdown-menu-content-transform-origin) overflow-y-auto rounded-md p-1 shadow-lg ring',
    menuItem:
        "text-default data-highlighted:before:bg-elevated/75 data-[variant=destructive]:text-error relative flex w-full cursor-default items-center gap-1.5 rounded-md p-1.5 text-sm outline-none select-none before:absolute before:inset-px before:-z-10 before:rounded-md data-disabled:opacity-75 [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-5 [&_svg:not([class*='text-'])]:text-dimmed",
    menuLabel: 'text-highlighted p-1.5 text-xs font-semibold',
    menuSeparator: 'bg-border -mx-1 my-1 h-px',
    sheetOverlay: 'bg-elevated/75 fixed inset-0 z-50',
    sheetContent: 'bg-default ring-default fixed z-50 flex flex-col shadow-lg ring focus:outline-none',
    sheetSide: {
        top: 'inset-x-0 top-0 max-h-full',
        right: 'inset-y-0 right-0 w-full max-w-md',
        bottom: 'inset-x-0 bottom-0 max-h-full',
        left: 'inset-y-0 left-0 w-full max-w-md',
    },
    sheetHeader: 'border-default flex flex-col gap-1 border-b p-4 sm:px-6',
    sheetTitle: 'text-highlighted font-semibold',
    sheetDescription: 'text-muted text-sm',
    sheetFooter: 'border-default mt-auto flex flex-col gap-1.5 border-t p-4 sm:px-6',
    sheetClose: 'text-muted hover:text-default absolute top-4 right-4 rounded-md p-1',
};
