<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ImageIcon from '@lucide/svelte/icons/image';
	import ImageOff from '@lucide/svelte/icons/image-off';

	interface Props {
		src: string | undefined;
		broken?: boolean;
		fit?: 'cover' | 'contain';
	}

	let { src, broken = false, fit = 'cover' }: Props = $props();

	let failedSrc = $state<string | undefined>();

	const failed = $derived(src !== undefined && src === failedSrc);
	const Icon = $derived(broken || failed ? ImageOff : ImageIcon);
</script>

{#if src !== undefined && !failed}
	<img
		class={fit}
		{src}
		alt=""
		loading="lazy"
		decoding="async"
		draggable="false"
		onerror={() => (failedSrc = src)}
	/>
{:else}
	<span class="placeholder" aria-hidden="true"><Icon class="studio-icon" /></span>
{/if}

<style>
	img {
		display: block;
		inline-size: 100%;
		block-size: 100%;
	}

	.cover {
		object-fit: cover;
	}

	.contain {
		object-fit: contain;
	}

	.placeholder {
		display: grid;
		place-items: center;
		inline-size: 100%;
		block-size: 100%;
		color: var(--studio-text-subtle);
	}
</style>
