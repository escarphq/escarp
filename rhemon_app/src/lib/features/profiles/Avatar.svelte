<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { MediaVariant } from '#lib/features/media/api.ts';
	import type { AvatarSize } from './avatar.ts';
	import DefaultAvatar from './DefaultAvatar.svelte';

	interface Props {
		defaultColor: number;
		variants: readonly MediaVariant[];
		size?: AvatarSize;
	}

	let { defaultColor, variants, size = 'small' }: Props = $props();

	const IMAGE_SIZES: Record<AvatarSize, string> = {
		small: '2rem',
		large: '6.5rem',
		profile: '6rem'
	};

	let failedSource = $state<string | null>(null);

	const source = $derived(variants.at(0)?.url);
	const sourceSet = $derived(variants.map(({ url, width }) => `${url} ${width}w`).join(', '));

	function detectEarlyFailure(image: HTMLImageElement) {
		if (image.complete && image.naturalWidth === 0) failedSource = image.getAttribute('src');
	}
</script>

{#if source && source !== failedSource}
	{#key source}
		<img
			class={['avatar', size]}
			src={source}
			srcset={sourceSet}
			sizes={IMAGE_SIZES[size]}
			alt=""
			decoding="async"
			{@attach detectEarlyFailure}
			onerror={() => (failedSource = source)}
		/>
	{/key}
{:else}
	<DefaultAvatar color={defaultColor} {size} />
{/if}

<style>
	.avatar {
		flex: none;
		border-radius: var(--radius-full);
		background-color: var(--color-surface-muted);
		object-fit: cover;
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
</style>
