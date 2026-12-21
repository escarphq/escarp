<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveComparisonPath, type ArticleAddress } from '#lib/features/articles/address.ts';
	import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		address: ArticleAddress;
		revertedRevisionId: string;
		createdAt?: string;
	}

	let { address, revertedRevisionId, createdAt }: Props = $props();
</script>

<a href={resolveComparisonPath(address, { to: revertedRevisionId })}>
	{createdAt === undefined
		? m.revision_reverted()
		: m.revision_reverted_date({ date: formatRevisionTimestamp(createdAt) })}
</a>
