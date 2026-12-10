import type { InjectionKey, Ref } from 'vue';

export { default as Avatar } from './Avatar.vue';
export { default as AvatarFallback } from './AvatarFallback.vue';
export { default as AvatarImage } from './AvatarImage.vue';

/** Whether the avatar's image has loaded, so the fallback can step aside. */
export const avatarLoaded: InjectionKey<Ref<boolean>> = Symbol('avatarLoaded');
