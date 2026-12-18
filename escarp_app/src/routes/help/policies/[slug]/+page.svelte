<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Notice from '#lib/components/ui/Notice.svelte';
	import HelpDocumentPage from '#lib/features/help/HelpDocumentPage.svelte';
	import { HELP_MESSAGES } from '#lib/features/help/messages.ts';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

{#snippet draftNotice()}
	<Notice title={HELP_MESSAGES.policies.draftTitle}>{HELP_MESSAGES.policies.draftText}</Notice>
{/snippet}

<HelpDocumentPage
	helpDocument={data.helpDocument}
	notice={data.helpDocument.draft ? draftNotice : undefined}
/>
