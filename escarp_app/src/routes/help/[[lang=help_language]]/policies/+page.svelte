<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Notice from '#lib/components/ui/Notice.svelte';
	import HelpTopicPage from '#lib/features/help/HelpTopicPage.svelte';
	import { m } from '#lib/paraglide/messages.js';

	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const noneInForce = $derived(data.topic.entries.every(({ draft }) => draft));
</script>

{#snippet draftNotice()}
	<Notice title={m.help_policies_not_in_force_title()}>
		{m.help_policies_not_in_force_text()}
	</Notice>
{/snippet}

<HelpTopicPage
	topic={data.topic}
	topics={data.topics}
	notice={noneInForce ? draftNotice : undefined}
/>
