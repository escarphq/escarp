<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { formatRecordTime } from '../audit/format.ts';
	import type { Admission } from './api.ts';
	import { describeAdmissionSource } from './labels.ts';

	interface Props {
		admission: Admission;
	}

	let { admission }: Props = $props();
</script>

<dl>
	<div>
		<dt>{m.console_admissions_source()}</dt>
		<dd>
			{describeAdmissionSource(admission.source)}
			{#if admission.grantedBy}
				· {admission.grantedBy.username}
			{/if}
		</dd>
	</div>
	<div>
		<dt>{m.console_admissions_granted()}</dt>
		<dd>{formatRecordTime(admission.grantedAt)}</dd>
	</div>
</dl>

<style>
	dl {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-5);
		margin: 0;
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}

	dl > div {
		display: flex;
		gap: var(--space-1);
	}

	dt::after {
		content: ':';
	}

	dd {
		margin: 0;
	}
</style>
