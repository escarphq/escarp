<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { m } from '#lib/paraglide/messages.js';
	import NoticeDetails from '../notice/NoticeDetails.svelte';
	import StateMark from '../StateMark.svelte';
	import {
		findProtectionPhase,
		type ProtectedArticle,
		type ProtectionEntry,
		type ProtectionPhase
	} from './api.ts';
	import ArticleTitle from './ArticleTitle.svelte';

	interface Props {
		protection: ProtectionEntry;
		article?: ProtectedArticle;
	}

	let { protection, article }: Props = $props();

	const PHASE_LABELS: Record<ProtectionPhase, () => string> = {
		active: m.console_state_active,
		expired: m.console_state_expired,
		lifted: m.console_state_lifted,
		replaced: m.console_state_replaced
	};

	const phase = $derived(findProtectionPhase(protection, new Date()));
</script>

<div class="entry">
	<p class="summary">
		{#if article}
			<a href={resolve('/console/protection/[article]', { article: article.id })}>
				<ArticleTitle title={article.title} language={article.language} />
			</a>
		{/if}
		<StateMark label={PHASE_LABELS[phase]()} emphasized={phase === 'active'} />
	</p>
	<NoticeDetails
		record={protection}
		reasonLabel={m.console_protection_reason()}
		endedLabel={PHASE_LABELS[phase]()}
	/>
</div>

<style>
	.entry {
		display: grid;
		gap: var(--space-3);
	}

	.summary {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-1) var(--space-3);
		overflow-wrap: anywhere;
	}

	a {
		font-weight: var(--font-weight-medium);
	}
</style>
