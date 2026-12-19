<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { StudioIcon } from '../ui/icon.ts';

	interface Props {
		icon: StudioIcon;
		title: string;
		text: string;
	}

	let { icon: Icon, title, text }: Props = $props();
</script>

<div class="notice">
	<Icon class="studio-icon" aria-hidden="true" />
	<div class="body">
		<p class="title">{title}</p>
		<p class="text">{text}</p>
	</div>
</div>

<style>
	.notice {
		display: grid;
		grid-template-columns: var(--studio-icon-size-sm) minmax(0, 1fr);
		gap: var(--studio-gap-4);
		padding: var(--studio-section-padding);
		border-block-end: 1px solid var(--studio-border);
	}

	.notice > :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
		margin-block-start: var(--studio-gap-1);
		color: var(--studio-text-subtle);
	}

	.body {
		display: grid;
		gap: var(--studio-gap-1);
	}

	.title {
		color: var(--studio-text);
		font-size: var(--studio-font-size-sm);
		font-weight: var(--font-weight-semibold);
	}

	.text {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
