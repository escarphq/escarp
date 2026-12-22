<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { AvatarSize } from './avatar.ts';

	interface Props {
		color: number;
		size?: AvatarSize | 'fill';
	}

	let { color, size = 'small' }: Props = $props();
</script>

<span
	class={['avatar', size]}
	style:background-color={`var(--color-avatar-${color})`}
	aria-hidden="true"
></span>

<style>
	.avatar {
		--mark-size: 57.63%;

		flex: none;
		display: inline-block;
		border-radius: var(--radius-full);
		forced-color-adjust: none;
	}

	.avatar::before {
		content: '';
		display: block;
		block-size: 100%;
		background-color: var(--color-on-avatar);
		mask: url('../../assets/favicon.svg') center / var(--mark-size) no-repeat;
	}

	.small {
		inline-size: var(--size-control-sm);
		block-size: var(--size-control-sm);
	}

	.large {
		inline-size: var(--size-profile-header-avatar, var(--size-thumbnail));
		block-size: var(--size-profile-header-avatar, var(--size-thumbnail));
	}

	.profile {
		inline-size: var(--size-profile-avatar);
		block-size: var(--size-profile-avatar);
	}

	.fill {
		inline-size: 100%;
		block-size: 100%;
	}
</style>
