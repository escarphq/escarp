<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Notice from '#lib/components/ui/Notice.svelte';

	interface Props {
		title: string;
		message: string;
	}

	let { title, message }: Props = $props();
</script>

<div role="alert">
	<Notice tone="danger" {title}>{message}</Notice>
</div>
