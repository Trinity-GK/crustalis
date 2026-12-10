// Vuetify kit: the shared menu, sheet, card and alert parts in Material Design's proportions, on the
// site's palette (Vuetify's own theme is off; kit.css gives its components the same colours).
export const styles = {
    cardHeader: 'grid auto-rows-min gap-1 px-4 has-data-[slot=card-action]:grid-cols-[1fr_auto]',
    cardTitle: 'text-xl leading-8 font-medium tracking-normal',
    cardDescription: 'text-muted-foreground text-sm',
    cardContent: 'px-4 text-sm',
    cardFooter: 'flex items-center gap-2 px-2',
    cardAction: 'col-start-2 row-span-2 row-start-1 self-start justify-self-end',
    alertTitle: 'col-start-2 text-base font-medium',
    alertDescription: 'col-start-2 text-sm',
    label: 'text-foreground/80 flex items-center gap-2 text-sm select-none',
    menuContent:
        'bg-popover text-popover-foreground z-50 max-h-(--reka-dropdown-menu-content-available-height) min-w-[7rem] overflow-y-auto rounded py-2 shadow-[0_5px_5px_-3px_rgb(0_0_0/0.2),0_8px_10px_1px_rgb(0_0_0/0.14),0_3px_14px_2px_rgb(0_0_0/0.12)]',
    menuItem:
        "data-highlighted:bg-foreground/5 data-[variant=destructive]:text-destructive flex min-h-12 w-full cursor-pointer items-center gap-4 px-4 text-base outline-none select-none data-disabled:opacity-40 [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-5 [&_svg:not([class*='text-'])]:opacity-60",
    menuLabel: 'text-muted-foreground px-4 py-2 text-sm',
    menuSeparator: 'bg-foreground/12 my-2 h-px',
    sheetOverlay: 'fixed inset-0 z-50 bg-black/32',
    sheetContent: 'bg-background text-foreground fixed z-50 flex flex-col shadow-2xl',
    sheetSide: {
        top: 'inset-x-0 top-0',
        right: 'inset-y-0 right-0 w-64 max-w-[85vw]',
        bottom: 'inset-x-0 bottom-0',
        left: 'inset-y-0 left-0 w-64 max-w-[85vw]',
    },
    sheetHeader: 'flex flex-col gap-1 px-4 pt-4 pb-2',
    sheetTitle: 'text-xl font-medium',
    sheetDescription: 'text-muted-foreground text-sm',
    sheetFooter: 'mt-auto flex flex-col gap-2 p-4',
    sheetClose: 'hover:bg-foreground/5 absolute top-3 right-3 grid size-10 place-items-center rounded-full',
};
