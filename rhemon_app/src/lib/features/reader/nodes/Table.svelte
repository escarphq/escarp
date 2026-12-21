<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { TableNode } from '#lib/features/documents/types.ts';
	import type { NodeProps } from '../context.ts';
	import Frame from '../Frame.svelte';
	import InlineContent from '../InlineContent.svelte';

	let { id, node, context }: NodeProps<TableNode> = $props();
</script>

<Frame {id} {node} {context} kind="block">
	<table class="table">
		<tbody>
			{#each node.rows as row, rowIndex (rowIndex)}
				<tr>
					{#each row.cells as cell (cell.id)}
						<td colspan={cell.colspan} rowspan={cell.rowspan}>
							<InlineContent content={cell.content} {context} />
						</td>
					{/each}
				</tr>
			{/each}
		</tbody>
	</table>
</Frame>
