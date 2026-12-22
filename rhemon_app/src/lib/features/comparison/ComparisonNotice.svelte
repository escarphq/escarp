<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	interface Props {
		title: string;
		text: string;
	}

	let { title, text }: Props = $props();
</script>

<div role="note">
	<p class="title">{title}</p>
	<p>{text}</p>
</div>

<style>
	div {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	.title {
		color: var(--color-text);
		font-weight: var(--font-weight-semibold);
	}
</style>
