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

<div class="empty-hint">
	<Icon class="studio-icon" aria-hidden="true" />
	<p class="title">{title}</p>
	<p class="text">{text}</p>
</div>

<style>
	.empty-hint {
		display: grid;
		justify-items: center;
		gap: var(--studio-gap-2);
		padding: var(--studio-gap-6) var(--studio-gap-6) var(--studio-gap-5);
		color: var(--studio-text-subtle);
		text-align: center;
	}

	.empty-hint :global(.studio-icon) {
		margin-block-end: var(--studio-gap-2);
	}

	.title {
		color: var(--studio-text-muted);
		font-weight: var(--font-weight-semibold);
	}

	.text {
		max-inline-size: 15rem;
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
