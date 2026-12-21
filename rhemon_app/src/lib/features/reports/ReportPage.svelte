<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import PageLayout from '#lib/components/layout/PageLayout.svelte';
	import Notice from '#lib/components/ui/Notice.svelte';
	import InlineMessage from '#lib/i18n/InlineMessage.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { ReportTarget } from './api.ts';
	import { hasAlternativeContact, type ReportContactLoad } from './contact.ts';
	import ReportForm from './ReportForm.svelte';

	interface Props {
		contact: ReportContactLoad;
		address: string;
		target: ReportTarget | null;
		legalNoticeUrl?: string;
	}

	let { contact, address, target, legalNoticeUrl }: Props = $props();

	let formUnavailable = $state(false);

	const formAvailable = $derived(
		contact.status === 'ready' && contact.contact.form && !formUnavailable
	);
	const alternative = $derived(
		contact.status === 'ready' && hasAlternativeContact(contact.contact) ? contact.contact : null
	);
</script>

{#snippet legalNotice()}
	{#if legalNoticeUrl}
		<p>
			<InlineMessage message={(notice: string) => m.report_legal_notice_text({ notice })}>
				<a href={legalNoticeUrl} rel="external">{m.footer_legal_notice()}</a>
			</InlineMessage>
		</p>
	{/if}
{/snippet}

{#snippet contactLinks(links: { email?: string; url?: string })}
	<ul class="contact-links">
		{#if links.email}
			<li><a href="mailto:{links.email}">{m.report_contact_email()}</a></li>
		{/if}
		{#if links.url}
			<li>
				<a href={links.url} rel="external noopener noreferrer" target="_blank">
					{m.report_contact_url()}
					<span class="visually-hidden">{m.report_contact_new_tab()}</span>
				</a>
			</li>
		{/if}
	</ul>
{/snippet}

<PageLayout title={m.report_title()} width="reading">
	<article class="report">
		<h1>{m.report_title()}</h1>
		<p class="intro">{m.report_intro()}</p>

		<section aria-labelledby="report-operator">
			<h2 id="report-operator">{m.report_operator_title()}</h2>
			<p>{m.report_operator_text()}</p>
			{@render legalNotice()}
		</section>

		<section aria-labelledby="report-include">
			<h2 id="report-include">{m.report_include_title()}</h2>
			<ul>
				<li>{m.report_include_address()}</li>
				<li>{m.report_include_reason()}</li>
				<li>{m.report_include_copyright()}</li>
				<li>{m.report_include_reach()}</li>
			</ul>
			<p>{m.report_include_documents()}</p>
		</section>

		<section aria-labelledby="report-contact">
			<h2 id="report-contact">
				{formAvailable ? m.report_form_title() : m.report_contact_title()}
			</h2>
			{#if contact.status === 'unavailable'}
				<Notice tone="danger" title={m.report_contact_unavailable_title()}>
					{m.report_contact_unavailable_text()}
				</Notice>
			{:else}
				{#if formAvailable}
					<ReportForm {address} {target} onunavailable={() => (formUnavailable = true)} />
				{:else if contact.contact.form}
					<Notice title={m.report_form_unavailable()} />
				{/if}
				{#if alternative}
					{#if formAvailable}
						<h3>{m.report_contact_alternative()}</h3>
					{/if}
					{@render contactLinks(alternative)}
				{:else if !formAvailable}
					<p>{m.report_contact_missing()}</p>
				{/if}
			{/if}
		</section>

		<section aria-labelledby="report-next">
			<h2 id="report-next">{m.report_next_title()}</h2>
			<p>{m.report_next_text()}</p>
			<p>{m.report_next_privacy()}</p>
		</section>

		<section aria-labelledby="report-again">
			<h2 id="report-again">{m.report_again_title()}</h2>
			<p>{m.report_again_text()}</p>
		</section>

		<section aria-labelledby="report-objection">
			<h2 id="report-objection">{m.report_objection_title()}</h2>
			<p>{m.report_objection_text()}</p>
		</section>
	</article>
</PageLayout>

<style>
	.report {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-6);
		overflow-wrap: anywhere;
	}

	h1 {
		font-size: var(--font-size-3xl);
	}

	h2 {
		font-size: var(--font-size-xl);
	}

	h3 {
		margin-block: var(--space-5) var(--space-2);
		font-size: var(--font-size-md);
	}

	.intro {
		font-size: var(--font-size-lg);
	}

	section {
		display: grid;
		gap: var(--space-3);
		align-content: start;
	}

	ul {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding-inline-start: var(--space-5);
	}

	.contact-links {
		padding-inline-start: 0;
		list-style: none;
	}

	.contact-links a {
		display: inline-flex;
		align-items: center;
		min-block-size: var(--size-control-sm);
	}

	@media (width < 48rem) {
		h1 {
			font-size: var(--font-size-2xl);
		}
	}
</style>
