<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Notice from '#lib/components/ui/Notice.svelte';
	import HelpDocumentPage from '#lib/features/help/HelpDocumentPage.svelte';
	import { m } from '#lib/paraglide/messages.js';

	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

{#snippet draftNotice()}
	<Notice title={m.help_policy_draft_title()}>{m.help_policy_draft_text()}</Notice>
{/snippet}

<HelpDocumentPage
	helpDocument={data.helpDocument}
	topics={data.topics}
	notice={data.helpDocument.draft ? draftNotice : undefined}
/>
