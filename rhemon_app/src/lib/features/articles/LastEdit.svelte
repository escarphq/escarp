<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import ProfileLink from '#lib/features/profiles/ProfileLink.svelte';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { RevisionInfo } from './api.ts';
	import { formatRevisionDate, formatRevisionTimestamp } from './format.ts';

	interface Props {
		revision: RevisionInfo;
	}

	let { revision }: Props = $props();

	function describeLastEdit(date: string, author: string): string {
		return revision.author
			? m.article_last_edited_by({ date, author })
			: m.article_last_edited({ date });
	}
</script>

<InlineMessage message={describeLastEdit}>
	<time datetime={revision.createdAt} title={formatRevisionTimestamp(revision.createdAt)}>
		{formatRevisionDate(revision.createdAt)}
	</time>
	{#snippet second()}
		{#if revision.author}
			<ProfileLink username={revision.author.username} kind={revision.author.kind} />
		{/if}
	{/snippet}
</InlineMessage>
