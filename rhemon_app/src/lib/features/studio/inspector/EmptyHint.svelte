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
	<p class="title">
		<Icon class="studio-icon" aria-hidden="true" />
		{title}
	</p>
	<p class="text">{text}</p>
</div>

<style>
	.empty-hint {
		display: grid;
		gap: var(--studio-gap-2);
		padding: var(--studio-section-padding);
		border-block-end: 1px solid var(--studio-border);
	}

	.title {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-3);
		color: var(--studio-text-muted);
		font-size: var(--studio-font-size-sm);
		font-weight: var(--font-weight-semibold);
	}

	.title :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
		color: var(--studio-text-subtle);
	}

	.text {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
