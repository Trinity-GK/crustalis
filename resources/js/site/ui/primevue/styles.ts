// PrimeVue kit: the shared menu, sheet, card and alert parts drawn with PrimeVue's theme variables
// (--p-…, from its Aura theme), so they match its components.
export const styles = {
    cardHeader: 'grid auto-rows-min gap-1 has-data-[slot=card-action]:grid-cols-[1fr_auto]',
    cardTitle: 'p-card-title',
    cardDescription: 'p-card-subtitle',
    cardContent: '',
    cardFooter: 'p-card-footer flex items-center',
    cardAction: 'col-start-2 row-span-2 row-start-1 self-start justify-self-end',
    alertTitle: 'col-start-2 font-semibold',
    alertDescription: 'col-start-2',
    label: 'flex items-center gap-2 font-medium select-none text-(--p-text-color)',
    menuContent:
        'z-50 min-w-48 overflow-y-auto rounded-(--p-content-border-radius) border border-(--p-content-border-color) bg-(--p-content-background) p-(--p-navigation-list-padding) text-(--p-content-color) shadow-(--p-overlay-navigation-shadow) max-h-(--reka-dropdown-menu-content-available-height)',
    menuItem:
        "flex w-full cursor-pointer items-center gap-(--p-navigation-item-gap) rounded-(--p-navigation-item-border-radius) p-(--p-navigation-item-padding) text-(--p-navigation-item-color) outline-none select-none data-highlighted:bg-(--p-navigation-item-focus-background) data-highlighted:text-(--p-navigation-item-focus-color) data-disabled:opacity-60 data-[variant=destructive]:text-red-600 [&_svg]:shrink-0 [&_svg]:text-(--p-navigation-item-icon-color) [&_svg:not([class*='size-'])]:size-4",
    menuLabel:
        'p-(--p-navigation-submenu-label-padding) font-(--p-navigation-submenu-label-font-weight) text-(--p-navigation-submenu-label-color)',
    menuSeparator: 'my-1 border-t border-(--p-content-border-color)',
    sheetOverlay: 'fixed inset-0 z-50 bg-(--p-mask-background)',
    sheetContent:
        'fixed z-50 flex flex-col gap-4 border-(--p-overlay-modal-border-color) bg-(--p-overlay-modal-background) text-(--p-overlay-modal-color) shadow-(--p-overlay-modal-shadow)',
    sheetSide: {
        top: 'inset-x-0 top-0 border-b',
        right: 'inset-y-0 right-0 w-3/4 border-l sm:max-w-sm',
        bottom: 'inset-x-0 bottom-0 border-t',
        left: 'inset-y-0 left-0 w-3/4 border-r sm:max-w-sm',
    },
    sheetHeader: 'flex flex-col gap-1.5 p-(--p-overlay-modal-padding) pb-0',
    sheetTitle: 'text-xl font-semibold',
    sheetDescription: 'text-(--p-text-muted-color)',
    sheetFooter: 'mt-auto flex flex-col gap-2 p-(--p-overlay-modal-padding)',
    sheetClose:
        'absolute top-4 right-4 grid size-8 place-items-center rounded-full text-(--p-text-muted-color) hover:bg-(--p-content-hover-background)',
};
