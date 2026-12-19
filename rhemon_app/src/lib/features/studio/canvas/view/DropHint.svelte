<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ImagePlus from '@lucide/svelte/icons/image-plus';

	interface Props {
		text: string;
	}

	let { text }: Props = $props();
</script>

<div class="drop-hint">
	<span class="label"><ImagePlus class="studio-icon" aria-hidden="true" />{text}</span>
</div>

<style>
	.drop-hint {
		position: absolute;
		inset: 0;
		z-index: var(--studio-layer-chrome);
		display: grid;
		align-items: end;
		justify-content: center;
		padding-block-end: var(--studio-gap-6);
		box-shadow: inset 0 0 0 2px var(--studio-accent);
		pointer-events: none;
	}

	.label {
		display: inline-flex;
		align-items: center;
		gap: var(--studio-gap-3);
		padding: var(--studio-gap-3) var(--studio-gap-5);
		border-radius: var(--studio-radius-lg);
		background-color: var(--studio-panel);
		box-shadow: var(--studio-shadow-menu);
		color: var(--studio-text);
	}
</style>
