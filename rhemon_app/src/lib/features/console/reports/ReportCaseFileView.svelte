<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { formatDateTime } from '#lib/features/account-settings/format.ts';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { findInstanceArticlePath, readExternalLink } from './links.ts';
	import type { ReportCaseFile } from './types.ts';

	interface Props {
		caseFile: ReportCaseFile | null;
		deletedAt: string | null;
		instanceOrigin: string;
	}

	let { caseFile, deletedAt, instanceOrigin }: Props = $props();

	const externalLink = $derived(caseFile ? readExternalLink(caseFile.targetUrl) : null);
	const instancePath = $derived(
		caseFile ? findInstanceArticlePath(caseFile.targetUrl, instanceOrigin) : null
	);
</script>

{#if caseFile === null}
	<Notice title={m.console_reports_file_deleted_title()}>
		{#if deletedAt}
			{m.console_reports_file_deleted_text({ date: formatDateTime(deletedAt) })}
		{:else}
			{m.console_reports_file_missing_text()}
		{/if}
	</Notice>
{:else}
	<dl>
		<div>
			<dt>{m.console_reports_file_address()}</dt>
			<dd>
				<span class="address">{caseFile.targetUrl}</span>
				<span class="links">
					{#if instancePath}
						<a href={instancePath}>{m.console_reports_file_open_here()}</a>
					{/if}
					{#if externalLink}
						<a href={externalLink} target="_blank" rel="noopener noreferrer nofollow external">
							{m.console_reports_file_open_address()}
							<span class="visually-hidden">{m.report_contact_new_tab()}</span>
						</a>
					{:else}
						<span class="muted">{m.console_reports_file_not_linked()}</span>
					{/if}
				</span>
			</dd>
		</div>
		<div>
			<dt>{m.console_reports_file_description()}</dt>
			<dd class="text" dir="auto">{caseFile.description}</dd>
		</div>
		<div>
			<dt>{m.console_reports_file_contact()}</dt>
			<dd>{caseFile.contactEmail}</dd>
		</div>
	</dl>
{/if}

<style>
	dl {
		display: grid;
		gap: var(--space-4);
		margin: 0;
	}

	dt {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	dd {
		display: grid;
		gap: var(--space-1);
		margin: 0;
		overflow-wrap: anywhere;
	}

	.text {
		max-inline-size: var(--measure-reading);
		white-space: pre-wrap;
		line-height: var(--line-height-normal);
	}

	.links {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-4);
		font-size: var(--font-size-sm);
	}

	.muted {
		color: var(--color-text-muted);
	}
</style>
