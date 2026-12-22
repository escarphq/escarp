<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import SelectField from '#lib/components/ui/SelectField.svelte';
	import TextField from '#lib/components/ui/TextField.svelte';
	import { focusFirstInvalidField } from '#lib/features/auth/focus.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { FilteredList } from '../filtered-list.svelte.ts';
	import {
		COMMENT_STATES,
		type CommentFilter,
		type CommentState,
		type ModeratedComment
	} from './api.ts';
	import { readArticleInput } from './filter.ts';
	import { describeCommentState } from './labels.ts';

	interface Props {
		comments: FilteredList<ModeratedComment, CommentFilter>;
	}

	let { comments }: Props = $props();

	const ANY = '';

	let articleInput = $state('');
	let articleError = $state<string>();
	let stateFilter = $state<CommentState | typeof ANY>(ANY);
	let form = $state<HTMLFormElement>();

	function applyArticle(event: SubmitEvent) {
		event.preventDefault();
		const read = readArticleInput(articleInput);
		articleError = read.ok ? undefined : read.error;
		if (!read.ok) {
			void focusFirstInvalidField(form);
			return;
		}
		comments.apply({ article: read.article });
	}
</script>

<div class="filters">
	<form bind:this={form} novalidate role="search" onsubmit={applyArticle}>
		<TextField
			type="search"
			label={m.console_comments_filter_article()}
			hint={m.console_comments_filter_article_hint()}
			autocomplete="off"
			spellcheck="false"
			bind:value={articleInput}
			error={articleError}
		/>
		<div>
			<Button type="submit">{m.console_comments_filter_apply()}</Button>
		</div>
	</form>
	<SelectField
		label={m.console_comments_filter_state()}
		options={[
			{ value: ANY, label: m.console_filter_any() },
			...COMMENT_STATES.map((value) => ({ value, label: describeCommentState(value) }))
		]}
		bind:value={stateFilter}
		onchange={() => comments.apply({ state: stateFilter || null })}
	/>
</div>
{#if comments.filter.author}
	<p class="author">
		<span>{m.console_comments_filter_author({ username: comments.filter.author.username })}</span>
		<Button variant="quiet" onclick={() => comments.apply({ author: null })}>
			{m.console_comments_filter_author_clear()}
		</Button>
	</p>
{/if}

<style>
	.filters {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		gap: var(--space-3) var(--space-4);
	}

	.filters form {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: var(--space-2);
	}

	.filters > :global(*),
	.filters form > :global(:first-child) {
		flex: 0 1 var(--size-drawer);
		min-inline-size: 0;
	}

	.author {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
		overflow-wrap: anywhere;
	}
</style>
