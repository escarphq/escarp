<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { m } from '#lib/paraglide/messages.js';
	import { getConsoleAccess } from '../console-access.svelte.ts';
	import { createWizardAddress } from '../redactions/list-address.ts';
	import { findCaseArticleId, findInstanceProfileUsername } from './links.ts';
	import type { ReportCase, ReportCaseFile } from './types.ts';

	interface Props {
		reportCase: ReportCase;
		caseFile: ReportCaseFile | null;
		instanceOrigin: string;
	}

	let { reportCase, caseFile, instanceOrigin }: Props = $props();

	const access = getConsoleAccess();
	const headingId = $props.id();

	const articleId = $derived(findCaseArticleId(reportCase));
	const username = $derived(
		reportCase.target?.type === 'account' && caseFile !== null
			? findInstanceProfileUsername(caseFile.targetUrl, instanceOrigin)
			: null
	);
	const showRedaction = $derived(articleId !== null && access.can('content.redact'));
	const showProtection = $derived(articleId !== null && access.can('articles.protect'));
	const showAccount = $derived(username !== null && access.can('accounts.restrict'));
</script>

{#if showRedaction || showProtection || showAccount}
	<section aria-labelledby={headingId}>
		<h3 id={headingId}>{m.console_reports_section_links()}</h3>
		<p class="hint">{m.console_reports_links_hint()}</p>
		<ul>
			{#if showRedaction && articleId !== null}
				<li>
					<a href={resolve(createWizardAddress(articleId, reportCase.reference))}>
						{m.console_reports_link_redaction()}
					</a>
				</li>
			{/if}
			{#if showProtection && articleId !== null}
				<li>
					<a href={resolve('/console/protection/[article]', { article: articleId })}>
						{m.console_reports_link_protection()}
					</a>
				</li>
			{/if}
			{#if showAccount && username !== null}
				<li>
					<a href={resolve('/console/accounts/[username]', { username })}>
						{m.console_reports_link_account({ username })}
					</a>
				</li>
			{/if}
		</ul>
	</section>
{/if}

<style>
	section {
		display: grid;
		gap: var(--space-3);
		align-content: start;
	}

	h3 {
		font-size: var(--font-size-lg);
	}

	.hint {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	ul {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	a {
		overflow-wrap: anywhere;
	}
</style>
