<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Notice from '#lib/components/ui/Notice.svelte';

	interface Props {
		message: string | null;
		detail?: string | null;
	}

	let { message, detail = null }: Props = $props();
</script>

<div class="status-region" role="status">
	{#if message && detail}
		<Notice tone="success" title={message}>{detail}</Notice>
	{:else if message}
		<Notice tone="success" title={message} />
	{/if}
</div>

<style>
	.status-region:empty {
		position: absolute;
	}
</style>
