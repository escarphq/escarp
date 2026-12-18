<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { findSectionHeading } from '#lib/features/documents/headings.ts';
	import type { SectionNode } from '#lib/features/documents/types.ts';
	import type { NodeProps } from '../context.ts';
	import NodeChildren from '../NodeChildren.svelte';

	let { id, context }: NodeProps<SectionNode> = $props();

	const headingId = $derived(findSectionHeading(context.document, context.tree, id));
</script>

<section aria-labelledby={headingId}>
	<NodeChildren {id} {context} />
</section>
