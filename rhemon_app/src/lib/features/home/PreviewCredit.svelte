<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ImageCreditText from '#lib/features/articles/ImageCreditText.svelte';
	import type { ImageCredit } from '#lib/features/articles/types.ts';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		credit: ImageCredit;
	}

	let { credit }: Props = $props();
</script>

<p class="preview-credit">
	<InlineMessage message={(text: string) => m.home_image_credit({ credit: text })}>
		<ImageCreditText {credit} />
	</InlineMessage>
</p>

<style>
	.preview-credit {
		position: relative;
		z-index: 1;
		color: var(--color-text-muted);
		font-family: var(--font-family-sans);
		font-size: var(--font-size-xs);
		line-height: var(--line-height-snug);
	}

	.preview-credit :global(a) {
		color: inherit;
		text-decoration-color: var(--color-border);
	}

	.preview-credit :global(a:hover) {
		color: var(--color-text);
		text-decoration-color: currentColor;
	}
</style>
