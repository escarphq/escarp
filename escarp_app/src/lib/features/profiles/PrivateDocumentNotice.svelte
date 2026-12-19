<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { onMount } from 'svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { isOwnProfileDocumentPrivate } from './api.ts';

	let visible = $state(false);

	onMount(async () => {
		visible = await isOwnProfileDocumentPrivate();
	});
</script>

{#if visible}
	<Notice title={m.profile_document_private_title()}>
		<p>{m.profile_document_private_message()}</p>
	</Notice>
{/if}
