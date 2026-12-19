<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { avatarHue, avatarInitial, type AvatarSize } from './avatar.ts';

	interface Props {
		username: string;
		displayName: string;
		size?: AvatarSize;
	}

	let { username, displayName, size = 'small' }: Props = $props();

	const hue = $derived(avatarHue(username));
	const initial = $derived(avatarInitial(displayName, username));
</script>

<span class={['avatar', size]} style:--avatar-hue={hue} aria-hidden="true">{initial}</span>

<style>
	.avatar {
		flex: none;
		display: inline-grid;
		place-items: center;
		border-radius: var(--radius-full);
		background-color: light-dark(
			oklch(91% 0.05 var(--avatar-hue)),
			oklch(37% 0.07 var(--avatar-hue))
		);
		color: light-dark(oklch(36% 0.1 var(--avatar-hue)), oklch(94% 0.03 var(--avatar-hue)));
		font-weight: var(--font-weight-semibold);
		line-height: 1;
		user-select: none;
	}

	.small {
		inline-size: var(--size-control-sm);
		block-size: var(--size-control-sm);
		font-size: var(--font-size-sm);
	}

	.large {
		inline-size: var(--size-thumbnail);
		block-size: var(--size-thumbnail);
		font-size: var(--font-size-2xl);
	}

	.profile {
		inline-size: var(--size-profile-avatar);
		block-size: var(--size-profile-avatar);
		font-size: var(--font-size-3xl);
	}
</style>
