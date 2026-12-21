<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { NodeId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import PanelSection from '../ui/PanelSection.svelte';
	import PropertyList, { type Property } from '../ui/PropertyList.svelte';
	import { describeNodeStructure, type NodeStructure } from './structure.ts';

	interface Props {
		id: NodeId;
	}

	let { id }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;

	const structure = $derived(describeNodeStructure(editor.document, editor.tree, id));

	function describeLevel(level: number): string {
		return level === 1
			? m.studio_structure_title_level()
			: m.studio_structure_section_level({ level });
	}

	function listProperties(details: NodeStructure): Property[] {
		const properties: Property[] = [];
		if (details.headingLevel !== undefined) {
			properties.push({
				label: m.studio_structure_level(),
				value: describeLevel(details.headingLevel)
			});
		} else {
			properties.push({
				label: m.studio_structure_section(),
				value: details.sectionTitle || m.studio_structure_top_level(),
				muted: details.sectionTitle === undefined
			});
		}
		properties.push({ label: m.studio_structure_depth(), value: String(details.sectionDepth) });
		properties.push({
			label: m.studio_reading_order(),
			value:
				details.readingPosition === undefined
					? m.studio_structure_not_read()
					: m.studio_structure_position({
							position: details.readingPosition,
							count: details.readingCount
						})
		});
		return properties;
	}
</script>

<PanelSection title={m.studio_structure_panel()}>
	<PropertyList properties={listProperties(structure)} />
</PanelSection>
