<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Notice from '#lib/components/ui/Notice.svelte';
	import HelpTopicPage from '#lib/features/help/HelpTopicPage.svelte';
	import { HELP_MESSAGES } from '#lib/features/help/messages.ts';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const noneInForce = $derived(data.topic.entries.every(({ draft }) => draft));
</script>

{#snippet draftNotice()}
	<Notice title={HELP_MESSAGES.policies.noneInForceTitle}>
		{HELP_MESSAGES.policies.noneInForceText}
	</Notice>
{/snippet}

<HelpTopicPage
	topic={data.topic}
	topics={data.topics}
	notice={noneInForce ? draftNotice : undefined}
/>
