// SPDX-License-Identifier: AGPL-3.0-only

import type { PreviewDocument } from '#lib/features/article-preview/types.ts';

export const developmentFixtureDocuments: Readonly<Record<string, PreviewDocument>> = {
	'lake-baikal': {
		lead: [
			{
				text: 'Lake Baikal is a rift lake in southern Siberia, Russia, between Irkutsk Oblast to the northwest and the Republic of Buryatia to the southeast. With a maximum depth of 1,642 metres it is the deepest lake in the world, and by volume it is the largest freshwater lake, holding roughly a fifth of the world’s unfrozen surface fresh water.',
				citations: ['britannica', 'unesco']
			},
			{
				text: 'Baikal is also considered one of the oldest lakes on Earth, with an estimated age of 25 to 30 million years. Its long isolation has produced an exceptionally diverse freshwater fauna, a large share of which is found nowhere else.',
				citations: ['unesco']
			}
		],
		sections: [
			{
				id: 'geography',
				title: 'Geography and hydrology',
				paragraphs: [
					{
						text: 'The lake is crescent-shaped and extends about 636 kilometres from southwest to northeast, with a width of up to 79 kilometres. Its surface lies about 455 metres above sea level.',
						citations: ['britannica']
					},
					{
						text: 'More than 300 rivers and streams flow into Baikal. The largest is the Selenga, which enters from the southeast. The Angara is the only river that drains the lake, flowing north from its southwestern end towards the Yenisei.',
						citations: ['britannica']
					},
					{
						text: 'Olkhon, the largest of the lake’s islands, lies close to the western shore. In winter the surface of the lake usually freezes over for several months.'
					}
				]
			},
			{
				id: 'geology',
				title: 'Geology',
				paragraphs: [
					{
						text: 'Baikal occupies the Baikal Rift Zone, where the Earth’s crust is slowly being pulled apart. The rift is still active, and earthquakes are frequent in the surrounding region.',
						citations: ['britannica']
					},
					{
						text: 'Beneath the lake bed, sediments several kilometres thick fill the rift, so the underlying basin is considerably deeper than the water column above it.',
						citations: ['kozhova']
					}
				]
			},
			{
				id: 'ecology',
				title: 'Ecology',
				paragraphs: [
					{
						text: 'Thousands of plant and animal species live in and around the lake, and a large proportion of them are endemic. The best known is the Baikal seal, or nerpa, one of the few seals that live exclusively in fresh water.',
						citations: ['unesco', 'kozhova']
					},
					{
						text: 'Other characteristic species include the omul, a whitefish of commercial importance, and the golomyanka, a translucent fish of the deep open water.',
						citations: ['kozhova']
					}
				]
			},
			{
				id: 'conservation',
				title: 'Conservation',
				paragraphs: [
					{
						text: 'Lake Baikal was inscribed on the UNESCO World Heritage List in 1996. Industrial pollution and growing tourism along its shores have been among the main concerns for its protection.',
						citations: ['unesco']
					}
				]
			}
		],
		facts: [
			{ label: 'Location', value: 'Siberia, Russia' },
			{ label: 'Type', value: 'Rift lake' },
			{ label: 'Primary inflow', value: 'Selenga' },
			{ label: 'Primary outflow', value: 'Angara' },
			{ label: 'Maximum length', value: '636 km' },
			{ label: 'Maximum width', value: '79 km' },
			{ label: 'Surface area', value: 'About 31,500 km²' },
			{ label: 'Maximum depth', value: '1,642 m' },
			{ label: 'Water volume', value: 'About 23,600 km³' },
			{ label: 'Surface elevation', value: 'About 455 m' },
			{ label: 'Largest island', value: 'Olkhon' },
			{ label: 'World Heritage Site', value: 'Since 1996' }
		],
		references: [
			{
				id: 'britannica',
				text: '“Lake Baikal”. Encyclopædia Britannica.',
				url: 'https://www.britannica.com/place/Lake-Baikal'
			},
			{
				id: 'unesco',
				text: '“Lake Baikal”. UNESCO World Heritage Centre.',
				url: 'https://whc.unesco.org/en/list/754'
			},
			{
				id: 'kozhova',
				text: 'Kozhova, O. M. and Izmest’eva, L. R. (1998). Lake Baikal: Evolution and Biodiversity. Leiden: Backhuys Publishers.'
			}
		],
		revision: {
			number: 14,
			revisedAt: '2026-11-08T06:50:00Z',
			author: 'Sample contributor',
			summary: 'Added the maximum recorded depth'
		}
	}
};
