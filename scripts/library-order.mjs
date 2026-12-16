// The Library's order of knowledge (user, 2026-11-24): BRANCH first, then
// subject, then section. Run once to rewrite data/manuals/manifest.json:
//
//   node scripts/library-order.mjs
//
// Every book goes on exactly one shelf, chosen by its END (what it is for);
// its skill families cross-list it. The script refuses to write if a book is
// unplaced, placed twice, or a family name is not in data/reference/skills.json.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..');
const path = join(root, 'data', 'manuals', 'manifest.json');
const manifest = JSON.parse(readFileSync(path, 'utf8'));
const families = new Set(JSON.parse(readFileSync(join(root, 'data', 'reference', 'skills.json'), 'utf8')).families.map((f) => f.name ?? f.family));

// ------------------------------------------------------------ the branches
// Each subject: [name, about, { section: [keys] }] or [name, about, [keys]].
const BRANCHES = [
  {
    name: 'Sacred Theology',
    numeral: 'I',
    definition:
      'Knowledge received from God\'s revelation, held by faith and reasoned about: Holy Scripture, doctrine, morals, worship and the spiritual life. In the Scholastic order it stands above the natural sciences, because its first principles come from revelation, not from reason alone.',
    basis: 'St Thomas Aquinas, Summa Theologiae I, q. 1, a. 1 and 5.',
    subjects: [
      ['Holy Scripture', 'The Bible and the Fathers\' commentary on it.', ['douay-rheims', 'vulgate-clementine-1914', 'haydock-commentary', 'catena-aurea-1-1', 'catena-aurea-1-2', 'catena-aurea-1-3', 'catena-aurea-2', 'catena-aurea-3-1', 'catena-aurea-3-2', 'catena-aurea-4-1', 'catena-aurea-4-2']],
      ['Doctrine and the catechism', 'What the Church teaches, from the catechism to the Summa, and its defense.', ['baltimore-catechism', 'roman-catechism', 'pegues-catechism-summa', 'summa-17611', 'summa-17897', 'summa-18755', 'summa-19950', 'summa-supp-v18', 'summa-supp-v19', 'summa-supp-v20', 'summa-supp-v21', 'chesterton-orthodoxy', 'chesterton-everlasting-man', 'cotter-humani-generis']],
      ['Moral and social teaching', 'Moral theology, and the Church\'s teaching on work, property and the state.', ['riley-epikeia', 'casti-connubii-1930', 'prummer-vademecum-1921', 'prummer-manuale-1', 'prummer-manuale-2', 'prummer-manuale-3', 'slater-moral-theology', ...Array.from({ length: 5 }, (_, i) => `koch-preuss-moral-theology-${i + 1}`), 'leo-xiii-encyclicals']],
      ['Liturgy and sacred music', 'The Mass, the Divine Office, the liturgical year and their chant.', ['divine-office', 'liber-usualis', 'gihr-holy-sacrifice', 'fortescue-the-mass', 'st-gregory-hymnal', ...Array.from({ length: 15 }, (_, i) => `liturgical-year-${i + 1}`)]],
      // Prayer books before the Council, and the Church's own prayers and sacramentals against evil (author, 2026-11-25).
      ['Prayer and devotion', 'The Church\'s prayer books for the laity, and her blessings and sacramentals against the powers of evil.', {
        'Prayer books and the missal': ['raccolta-1910', 'garden-of-the-soul', 'roman-missal-laity', 'holy-week-book-1913', 'missale-romanum-1962'],
        'Deliverance: blessings, sacramentals and protection from evil': ['rituale-romanum-1903', 'lambing-sacramentals', 'theiler-holy-water'],
      }],
      ['Feasts, saints and customs', 'The saints of each day, and the feasts as the faithful kept them at church and at home.', ['butler-lives-saints-1894', 'butler-moveable-feasts', 'sullivan-externals']],
      ['The spiritual life', 'Prayer, virtue and the soul\'s way to God, from the masters of the interior life.', ['imitation-of-christ', 'augustine-confessions', 'john-cross-1', 'john-cross-2', 'teresa-life', 'teresa-way', 'teresa-castle', 'teresa-foundations', 'de-sales-devout-life', 'scupoli-spiritual-combat', 'caussade-abandonment']],
      ['The Church in history', 'The saints, and history read in the light of the City of God.', ['shea-lives-of-saints', 'augustine-city-of-god-1', 'augustine-city-of-god-2']],
    ],
  },
  {
    name: 'The Arts of Learning',
    numeral: 'II',
    definition:
      'The tools of all study. The seven liberal arts are kept whole: the Trivium (grammar, logic and rhetoric) for words and reasoning, and the Quadrivium (arithmetic, geometry, music and astronomy) for number and measure. Literature sits beside grammar and rhetoric, with languages and the craft of study. They come before the sciences because every science is learned through them.',
    basis: 'Hugh of St Victor, Didascalicon, Book II–III; Martianus Capella; the medieval schools.',
    subjects: [
      ['Introduction to the liberal arts', 'What the seven arts are and how the schools taught them.', ['abelson-seven-liberal-arts']],
      ['The Trivium', 'The arts of the word: speaking correctly, reasoning truly and persuading well.', {
        Grammar: ['webster-1913', 'roget-mawson-1911', 'allen-greenough-latin', 'latin-for-beginners', 'goodwin-greek-grammar', 'reed-kellogg-higher-lessons', 'elements-of-style'],
        Logic: ['aristotle-organon-1', 'aristotle-organon-2', 'clarke-logic', 'joseph-introduction-logic', 'thouless-straight-crooked'],
        Rhetoric: ['aristotle-rhetoric', 'cicero-on-oratory', 'quintilian-institutes-1', 'quintilian-institutes-2', 'public-speaking'],
      }],
      ['Literature and poetry', 'The great books the Trivium trains a reader for.', {
        'Epic and drama': ['homer-iliad', 'homer-odyssey', 'virgil-aeneid', 'dante-divine-comedy', 'shakespeare-complete'],
        Poetry: ['thompson-poems', 'hopkins-poems'],
        'Stories and novels': ['manzoni-betrothed', 'wiseman-fabiola', 'sienkiewicz-quo-vadis', 'chesterton-father-brown', 'aesop-fables', 'lang-blue-fairy-book'],
        Lives: ['plutarch-lives'],
        // Ancient and medieval sayings (author, 2026-11-25), checked against the Index.
        'Proverbs and maxims': ['riley-latin-quotations', 'publilius-syrus'],
      }],
      ['The Quadrivium', 'The arts of number: number itself, number in space, number in time, and number in space and time.', {
        Arithmetic: ['nicomachus-arithmetic'],
        Geometry: ['euclid-elements-1', 'euclid-elements-2', 'euclid-elements-3'],
        Music: ['grammar-of-plainsong', 'prout-harmony', 'aristoxenus-harmonics'],
        Astronomy: ['young-manual-astronomy', 'heath-aristarchus', 'dreyer-planetary-systems'],
      }],
      ['Languages', 'Living languages for neighbors and travel, and sign language.', ['fsi-spanish-1', 'fsi-spanish-2', 'fsi-spanish-3', 'fsi-spanish-4', 'sign-language']],
      ['Study, teaching and thinking', 'How to study, how to teach, and how thought and invention work.', {
        // The medieval counsel first (author, 2026-11-24), then the Catholic teachers of the art.
        'How to study': ['spalding-education-higher-life', 'azarias-books-and-reading', 'erasmus-aim-method-education', 'lacordaire-letters-young-men', 'how-to-study', 'dimnet-art-thinking'],
        'Teaching and the schools': ['pius-xi-christian-education', 'drane-christian-schools-scholars', 'walsh-education-how-old-the-new', 'willmann-science-education-1', 'willmann-science-education-2', 'shields-philosophy-education', 'spalding-means-ends-education', 'newman-idea-university', 'mason-home-education', 'montessori-method', 'james-talks-teachers'],
        'Thought and invention': ['wallas-art-of-thought', 'ribot-creative-imagination'],
      }],
    ],
  },
  {
    name: 'Theoretical Knowledge',
    numeral: 'III',
    definition:
      'Knowledge sought for its own sake, to know what is true. First philosophy studies being and its causes; natural theology, what reason alone can know of God; natural philosophy, nature, living things and the soul, with the natural sciences that grew from it.',
    basis: 'Aristotle, Metaphysics VI.1; Boethius, De Trinitate II.',
    subjects: [
      ['First philosophy', 'Being, its principles and causes: the Scholastic manuals.', ['rickaby-scholasticism', 'signoriello-lexicon', 'mercier-scholastic-1', 'mercier-scholastic-2', 'rickaby-general-metaphysics']],
      ['Natural theology', 'What reason, without revelation, can know of God and providence.', ['boedder-natural-theology', 'aquinas-of-god-and-his-creatures', 'boethius-consolation']],
      ['Natural philosophy and the sciences', 'Nature studied by reason and observation.', {
        Method: ['bacon-novum-organum'],
        'Chemistry and physics': ['elementary-chemistry', 'faraday-chemical-history-candle'],
        'Life and natural history': ['comstock-nature-study', 'white-natural-history-selborne'],
        'The soul and the mind': ['hicks-aristotle-de-anima', 'maher-psychology', 'james-psychology-briefer'],
      }],
    ],
  },
  {
    name: 'Practical Knowledge',
    numeral: 'IV',
    definition:
      'Knowledge for acting well. Ethics governs one person\'s life; economics, in its first sense of oikonomia, governs the household: its preparedness, children, relationships and accounts; politics governs the common life: law, guilds, leadership, negotiation and war.',
    basis: 'Aristotle, Nicomachean Ethics I.2 and VI.8; Politics I; St Thomas, Commentary on the Ethics, prologue.',
    subjects: [
      // The app's eight principles (About), one section each (author, 2026-11-25).
      ['The eight principles', 'Books behind the eight principles this app is built on (About › Principles), one section each.', {
        '1. Systems Thinking': ['ashby-introduction-cybernetics'],
        '2. Resilience': ['nist-community-resilience-1'],
        '3. Antifragility': ['seneca-moral-essays-1'],
        '4. Communitarianism': ['mcnabb-church-and-land', 'ryan-distributive-justice'],
        '5. Ecological Systems': ['clements-plant-succession'],
        '6. Network Science': ['cooley-social-organization', 'moreno-who-shall-survive'],
        '7. Complexity Science': ['poincare-science-method'],
        '8. Game Theory': ['cournot-theory-of-wealth', 'nordstrom-game-theory'],
      }],
      ['Ethics', 'The good life of one person: virtue, character and self-command.', ['aristotle-ethics', 'aquinas-ethicus-1', 'aquinas-ethicus-2', 'rickaby-moral-philosophy', 'cronin-special-ethics', 'epictetus-discourses', 'marcus-meditations', 'franklin-autobiography']],
      ['Economics: running the household', 'Oikonomia: keeping a household ready, raising its children, keeping its peace and its accounts.', {
        Preparedness: ['fema-are-you-ready', 'fema-cert'],
        'Survival and the outdoors': ['atp-3-50-21', 'fm-21-76', 'fm-21-76-1', 'tc-21-3', 'bsa-1911', 'kephart-camping-woodcraft'],
        Children: ['infant-care-1929', 'your-child-one-to-six'],
        'Relationships and communication': ['follett-creative-experience', 'fema-is-242'],
        Accounts: ['farm-bookkeeping', 'rowe-bookkeeping', 'fb-1757-diets-family-income'],
        // Surviving without a home (author, 2026-11-30): the Library's own guides and cards sit here.
        'Without a home': [],
      }],
      ['Politics: the common life', 'The city and its order: how people govern, trade, judge, lead and defend together.', {
        'Political philosophy': ['plato-republic', 'aristotle-politics', 'federalist', 'follett-new-state'],
        'Political economy': ['wealth-of-nations', 'bastiat-essays', 'progress-poverty', 'servile-state', 'outline-of-sanity', 'mutual-aid', 'fields-factories'],
        'Guilds and the village': ['english-gilds', 'gild-merchant', 'medieval-village'],
        'Law and order': ['blackstone-students', 'roberts-rules', 'wigmore-judicial-proof', 'gross-criminal-investigation', 'fm-3-19-13', 'nij-crime-scene', 'nij-eyewitness', 'nij-fire-arson'],
        // Arbitration and mediation (author, 2026-11-24): settling disputes without a court.
        'Arbitration and mediation': ['jeans-conciliation-arbitration', 'cohen-commercial-arbitration', 'morse-law-arbitration-award'],
        'Leadership and negotiation': ['fm-22-100', 'negotiation-operational', 'negotiation-tactical'],
        'War, scouting and intelligence': ['scouting-patrolling-1943', 'fm-21-75', 'fm-7-8', 'mcdp-1', 'small-wars', 'art-of-war', 'on-war', 'heuer-psychology-analysis', 'cia-tradecraft-primer', 'red-team-handbook', 'baden-powell-spy', 'jomini-art-of-war', 'infantry-in-battle', 'fm-2-22-3'],
        // Batch G (author, 2026-11-25): protecting, rescuing and subduing; supplying and moving.
        'Defense, rescue and logistics': ['fm-5-103', 'fm-3-06-11', 'fm-3-19-15', 'jp-3-50', 'thorpe-pure-logistics'],
      }],
    ],
  },
  {
    name: 'Productive Knowledge',
    numeral: 'V',
    definition:
      'Knowledge for making: the arts whose end is a work outside the maker. They follow Hugh of St Victor\'s seven mechanical arts, in the household\'s order: agriculture; hunting and the table; medicine; fabric-making; armament (building, tools, smithing, machines, electricity and water works); commerce and navigation; and theatrics (games, sport and performance).',
    basis: 'Aristotle, Nicomachean Ethics VI.4; Hugh of St Victor, Didascalicon, Book II, chapters 20–27.',
    subjects: [
      ['Agriculture', 'Working the land: soil, seed, orchard, woodland and livestock.', {
        'Soil and compost': ['king-soil', 'hopkins-soil-fertility', 'farmers-forty-centuries'],
        'Gardens and seed': ['fb-255-home-garden', 'fb-856-garden-pests', 'tracy-saving-seeds', 'fb-1587-mushrooms', 'morris-ten-acres-enough'],
        'Orchards and grafting': ['bailey-nursery-book', 'bailey-pruning-book', 'tree-crops'],
        'Woodland and coppice': ['pinchot-primer-forestry-1', 'pinchot-primer-forestry-2', 'cheyney-farm-woodlot', 'ax-to-grind', 'maple-sirup'],
        'Livestock, draft animals and hay': ['plumb-types-breeds', 'fb-1508-poultry', 'fb-1090-rabbits', 'fb-920-goats', 'beekeeping-us', 'fb-1832-fences', 'mcclure-haymaking'],
        'Veterinary care': ['usda-diseases-horse', 'usda-diseases-cattle'],
      }],
      ['Hunting and the table', 'Venatio: taking food from the wild, and keeping, cooking and brewing it.', {
        'Hunting, trapping, fishing and foraging': ['steel-traps', 'harding-deadfalls-snares', 'fm-23-9', 'pope-bow-and-arrow', 'rhead-fish-fishing', 'srac-454'],
        'Preserving and storing': ['usda-canning-0', 'usda-canning-1', 'usda-canning-2', 'usda-canning-3', 'usda-canning-4', 'usda-canning-5', 'usda-canning-6', 'usda-canning-7', 'fb-984-drying', 'fb-1939-storage', 'fb-1186-pork', 'fb-1424-vinegar', 'fb-1734-cheese', 'tomlinson-common-salt'],
        'Cooking and baking': ['fb-389-bread', 'army-cook-1935', 'aunt-sammy-selections'],
        'Brewing and cider': ['booth-art-brewing', 'alwood-cider-making'],
      }],
      ['Medicine', 'Restoring and keeping health: first aid, nursing, birth, public health, the mind and the herbals.', {
        'First aid and emergency care': ['fm-4-25-11', 'st-31-91b-sf-medical', 'hospital-corpsman', 'ships-medicine-chest'],
        'Nursing the sick at home': ['home-hygiene-1922', 'nightingale-notes-nursing'],
        Midwifery: ['prenatal-care-1914', 'jardine-midwifery'],
        'Sanitation and public health': ['fb-1227-sewage', 'cdc-principles-epidemiology'],
        'The mind under strain': ['pfa-field-guide', 'spr-field-guide', 'samhsa-tip-57', 'fm-6-22-5', 'va-brief-cbt'],
        Herbals: ['usda-medicinal-plants-1930', 'culpeper-herbal', 'millspaugh-medicinal-plants'],
      }],
      ['Fabric-making', 'Lanificium: every art of spinning, weaving, sewing and working hide and fiber.', {
        'Spinning, weaving and dyeing': ['woolman-textiles', 'hooper-hand-loom-weaving', 'mairet-vegetable-dyes', 'fb-669-fiber-flax'],
        'Sewing and laundering': ['coates-sewing', 'fb-1497-laundering', 'fb-1925-abc-mending'],
        'Leather, shoes and harness': ['fb-1334-tanning', 'leno-boot-shoemaking', 'hasluck-harness-making'],
        'Baskets, brooms and rope': ['hasluck-basket-work', 'white-how-to-make-baskets', 'broom-corn-and-brooms', 'knots-verrill'],
      }],
      ['Armament: building, tools and machines', 'Armatura: building in wood, stone and earth; water works; and working metal, machines and power.', {
        'Water works: wells, supply, purification and plumbing': ['pc-wells', 'pc-water-purification', 'fm-10-52', 'fm-3-34-471'],
        'Building and timber framing': ['fm-5-426', 'navedtra-14043', 'hodgson-modern-carpentry', 'halsted-barn-plans', 'farmer-own-builder', 'beard-shelters', 'wicks-log-cabins', 'vitruvius', 'wood-handbook', 'moxon'],
        'Masonry, lime, brick and earth': ['purchase-practical-masonry', 'gillmore-limes-mortars', 'dobson-bricks-tiles', 'usda-rammed-earth', 'usda-adobe', 'fb-1452-painting-farm'],
        'Roofs, stoves, cellars and ice houses': ['edgar-roof-coverings', 'fb-1889-fireplaces', 'senner-heating-farm-home', 'corbett-ice-houses'],
        'Mills, water and wind power': ['evans-young-millwright', 'powell-windmills', 'small-wind-guidebook'],
        'Field engineering': ['engineer-field-manual-1917', 'fm-5-125', 'fm-3-34-343'],
        'Smithing and metal': ['practical-blacksmithing', 'tc-9-524', 'tm-9-237'],
        'Engines and machines': ['basic-machines', 'audels-gas-engine', 'tm-9-2700', 'nasa-se-handbook'],
        'Electricity and radio': ['tm-11-455', 'kuphaldt-circuits-dc', ...Array.from({ length: 24 }, (_, i) => `neets-${String(i + 1).padStart(2, '0')}`)],
        'Computers and programming': ['kuphaldt-circuits-digital', 'sicp', 'erickson-algorithms'],
        'Workshop crafts': ['sturt-wheelwrights-shop', 'cooperage', 'potters-craft', 'soap-making', 'brannt-soap-candles', 'klar-wood-distillation', 'sign-painting', 'moxon-printing'],
      }],
      ['Commerce and navigation', 'Navigatio: travel and trade by land and water.', {
        'Maps and land navigation': ['fm-21-26'],
        'Seamanship and navigation at sea': ['knight-modern-seamanship', 'bowditch-navigator', 'quartermaster'],
      }],
      ['Theatrics: games, sport and performance', 'Theatrica: play, exercise, song and the arts of the gathering.', {
        'Games and play': ['bancroft-games', 'newell-games-songs'],
        'Exercise and sport': ['army-pt-1914'],
        Songs: ['sharp-appalachian-folk-songs'],
      }],
    ],
  },
];

// --------------------------------------------------------------- new books
// [key, file, archive.org identifier, pdf in that item, title, summary, license year or 'gov', families]
const IA = (id, f) => `https://archive.org/download/${id}/${f}`;
const NEW = [
  ['king-soil', 'king-soil-1895.pdf', 'soilitsnaturere00king', 'soilitsnaturere00king_bw.pdf', 'The Soil: Its Nature, Relations, and Fundamental Principles of Management (F. H. King, 1895)', 'How soil holds water, air and plant food, and how tillage, drainage and manure change it.', 1895, ['Gardening and Seed', 'Farming and Animal Care']],
  ['hopkins-soil-fertility', 'hopkins-soil-fertility-1910.pdf', 'soilfertilityper00hopkiala', 'soilfertilityper00hopkiala.pdf', 'Soil Fertility and Permanent Agriculture (Cyril G. Hopkins, 1910)', 'Keeping land fertile for generations: rotation, legumes, manure, lime and rock phosphate.', 1910, ['Farming and Animal Care', 'Gardening and Seed']],
  ['tracy-saving-seeds', 'fb-884-saving-seeds-1917.pdf', 'CAT87202632', 'farmbul0884.pdf', 'Saving Vegetable Seeds for the Home and Market Garden (USDA Farmers\' Bulletin 884, 1917)', 'Choosing seed plants, keeping varieties pure, and drying and storing the seed.', 'gov', ['Gardening and Seed']],
  ['bailey-nursery-book', 'bailey-nursery-book-1913.pdf', 'nurserybookcompl00bailrich', 'nurserybookcompl00bailrich.pdf', 'The Nursery-Book: A Complete Guide to the Multiplication of Plants (L. H. Bailey)', 'Seeds, layers, cuttings, grafting and budding, plant by plant.', 1913, ['Gardening and Seed']],
  ['bailey-pruning-book', 'bailey-pruning-book-1898.pdf', 'pruningbookmonog00bailrich', 'pruningbookmonog00bailrich.pdf', 'The Pruning-Book (L. H. Bailey, 1898)', 'Why and how to prune and train fruit trees, vines, bushes and hedges.', 1898, ['Gardening and Seed']],
  ['pinchot-primer-forestry-1', 'pinchot-primer-forestry-1-1899.pdf', '1primerofforestry00pincrich', '1primerofforestry00pincrich_bw.pdf', 'A Primer of Forestry, Part I: The Forest (Gifford Pinchot, USDA, 1899)', 'How a forest grows: trees, light, soil, and the life of a stand.', 'gov', ['Science and Nature Study', 'Fire, Heat and Light']],
  ['pinchot-primer-forestry-2', 'pinchot-primer-forestry-2-1900.pdf', 'p2primerofforest00pincuoft', 'p2primerofforest00pincuoft_bw.pdf', 'A Primer of Forestry, Part II: Practical Forestry (Gifford Pinchot, USDA, 1900)', 'Cutting a woodland so it renews itself: thinning, sprouting (coppice) and seed trees.', 'gov', ['Fire, Heat and Light', 'Carpentry']],
  ['cheyney-farm-woodlot', 'cheyney-farm-woodlot-1914.pdf', 'farmwoodlothandb00cheyuoft', 'farmwoodlothandb00cheyuoft_bw.pdf', 'The Farm Woodlot (E. G. Cheyney and J. P. Wentling, 1914)', 'Managing a farm\'s own woods for fuel, posts and timber, including coppice.', 1914, ['Fire, Heat and Light', 'Farming and Animal Care']],
  ['plumb-types-breeds', 'plumb-types-breeds-1906.pdf', 'typesbreedsoffar00plum', 'typesbreedsoffar00plum.pdf', 'Types and Breeds of Farm Animals (Charles S. Plumb, 1906)', 'Horses, draft animals, cattle, sheep, goats and swine: the breeds and what each is for.', 1906, ['Farming and Animal Care']],
  ['mcclure-haymaking', 'fb-943-haymaking-1918.pdf', 'CAT87202550', 'farmbul0943.pdf', 'Haymaking (USDA Farmers\' Bulletin 943, 1918)', 'Cutting, curing, raking and stacking hay so it keeps through winter.', 'gov', ['Farming and Animal Care']],
  ['usda-diseases-horse', 'usda-diseases-horse-1911.pdf', 'diseasesofhorse00unitiala', 'diseasesofhorse00unitiala.pdf', 'Special Report on Diseases of the Horse (USDA Bureau of Animal Industry, 1911)', 'The government\'s farm veterinary manual for horses and mules: signs, care and treatment.', 'gov', ['Farming and Animal Care']],
  ['usda-diseases-cattle', 'usda-diseases-cattle-1916.pdf', 'cu31924000868418', 'cu31924000868418_bw.pdf', 'Special Report on Diseases of Cattle (USDA Bureau of Animal Industry, 1916)', 'Cattle health and disease for the farm: feeding, calving, wounds and contagions.', 'gov', ['Farming and Animal Care']],
  ['rhead-fish-fishing', 'rhead-fish-fishing-1908.pdf', 'bookoffishfishin00rhea', 'bookoffishfishin00rhea_bw.pdf', 'The Book of Fish and Fishing (Louis Rhead, 1908)', 'Fresh and salt water fish, where they lie, and the tackle and baits that take them.', 1908, ['Hunting, Trapping and Fishing']],
  ['tomlinson-common-salt', 'tomlinson-common-salt-1850.pdf', 'b33027341', 'b33027341.pdf', 'The Natural History of Common Salt (Charles Tomlinson, 1850)', 'Where salt comes from, how it is made from brine and sea water, and its uses in keeping food.', 1850, ['Food Preservation', 'Science and Nature Study']],
  ['booth-art-brewing', 'booth-art-brewing-1829.pdf', 'artofbrewing00bootrich', 'artofbrewing00bootrich_bw.pdf', 'The Art of Brewing (David Booth, 1829)', 'Malting, mashing, boiling, fermenting and keeping beer and ale, for the home and small brewer.', 1829, ['Brewing']],
  ['alwood-cider-making', 'alwood-cider-making-1903.pdf', 'studyofcidermaki00alworich', 'studyofcidermaki00alworich.pdf', 'A Study of Cider Making in France, Germany, and England (USDA Bureau of Chemistry, 1903)', 'How the old cider countries press, ferment and keep cider, compared with American practice.', 'gov', ['Brewing', 'Food Preservation']],
  ['nightingale-notes-nursing', 'nightingale-notes-nursing-1860.pdf', 'notesonnursingwh00nigh', 'notesonnursingwh00nigh_bw.pdf', 'Notes on Nursing: What It Is, and What It Is Not (Florence Nightingale, 1860)', 'Caring for the sick at home: fresh air, light, cleanliness, quiet, food and observation.', 1860, ['Caregiving', 'Hygiene and Sanitation']],
  ['prenatal-care-1914', 'prenatal-care-1914.pdf', 'prenatalcare00unitrich', 'prenatalcare00unitrich_bw.pdf', 'Prenatal Care (U.S. Children\'s Bureau, 1914)', 'The government\'s guide for expectant mothers: health in pregnancy, warning signs, and getting ready for birth.', 'gov', ['Caregiving', 'First Aid and Medicine']],
  ['jardine-midwifery', 'jardine-midwifery-1899.pdf', 'practicaltextboo00jard', 'practicaltextboo00jard_bw.pdf', 'A Practical Text-book of Midwifery for Nurses and Students (Robert Jardine, 1899)', 'Normal labor, the newborn, and complications, for the nurse or midwife attending a birth.', 1899, ['First Aid and Medicine', 'Caregiving']],
  ['culpeper-herbal', 'culpeper-complete-herbal-1880.pdf', 'culpeperscomplet00culpuoft', 'culpeperscomplet00culpuoft_bw.pdf', 'Culpeper\'s Complete Herbal (Nicholas Culpeper; 1880 edition)', 'The classic English herbal of 1653: each plant, where it grows, and its old uses. History, not a dosing guide.', 1880, ['Herbal Apothecary']],
  ['millspaugh-medicinal-plants', 'millspaugh-american-medicinal-plants-1887.pdf', 'americanmedicina00mill', 'americanmedicina00mill.pdf', 'American Medicinal Plants (Charles F. Millspaugh, 1887)', 'North American medicinal plants, each drawn from life, with its botany and 19th-century uses.', 1887, ['Herbal Apothecary', 'Foraging and Wild Food']],
  ['woolman-textiles', 'woolman-textiles-1913.pdf', 'textileshandbook00woolrich', 'textileshandbook00woolrich_bw.pdf', 'Textiles: A Handbook for the Student and the Consumer (Woolman and McGowan, 1913)', 'Wool, cotton, flax and silk from fiber to cloth: spinning, weaving, dyeing and care.', 1913, ['Textiles and Sewing']],
  ['hooper-hand-loom-weaving', 'hooper-hand-loom-weaving-1920.pdf', 'handloomweavingp00hooprich', 'handloomweavingp00hooprich.pdf', 'Hand-loom Weaving, Plain and Ornamental (Luther Hooper)', 'Building and dressing a hand loom, and weaving plain and patterned cloth.', 1920, ['Textiles and Sewing']],
  ['mairet-vegetable-dyes', 'mairet-vegetable-dyes-1916.pdf', 'bookonvegetabled00mairrich', 'bookonvegetabled00mairrich.pdf', 'A Book on Vegetable Dyes (Ethel Mairet, 1916)', 'Dyeing wool and other fibers with plants: mordants, recipes and colors.', 1916, ['Textiles and Sewing']],
  ['leno-boot-shoemaking', 'leno-boot-shoemaking-1889.pdf', 'artofbootshoemak00leno', 'artofbootshoemak00leno.pdf', 'The Art of Boot and Shoemaking (John Bedford Leno, 1889)', 'Measuring, lasts, cutting, closing and making boots and shoes by hand, and mending them.', 1889, ['Leather and Shoemaking']],
  ['hasluck-harness-making', 'hasluck-harness-making-1904.pdf', 'harnessmaking00hasl', 'harnessmaking00hasl_bw.pdf', 'Harness Making (Paul N. Hasluck, 1904)', 'Tools, stitching, and making collars, bridles, saddles and harness for working animals.', 1904, ['Leather and Shoemaking', 'Farming and Animal Care']],
  ['hasluck-basket-work', 'hasluck-basket-work-1914.pdf', 'basketworkofallk00hasliala', 'basketworkofallk00hasliala_bw.pdf', 'Basket Work of All Kinds (Paul N. Hasluck)', 'Willow, cane and rush: baskets, hampers, chairs and mats.', 1914, ['Arts and Crafts']],
  ['white-how-to-make-baskets', 'white-how-to-make-baskets-1901.pdf', 'howtomakebaskets00whitrich', 'howtomakebaskets00whitrich.pdf', 'How to Make Baskets (Mary White, 1901)', 'A beginner\'s course in basketry with reed, raffia and native materials.', 1901, ['Arts and Crafts']],
  ['broom-corn-and-brooms', 'broom-corn-and-brooms-1876.pdf', 'broomcornbroomst00newyrich', 'broomcornbroomst00newyrich.pdf', 'Broom-Corn and Brooms (Orange Judd, 1876)', 'Raising broom corn and making brooms by hand on a small scale.', 1876, ['Arts and Crafts', 'Farming and Animal Care']],
  ['sturt-wheelwrights-shop', 'sturt-wheelwrights-shop-1923.pdf', 'wheelwrightsshop00stur', 'wheelwrightsshop00stur.pdf', 'The Wheelwright\'s Shop (George Sturt, 1923)', 'A village wheelwright\'s own account of choosing timber and building wagons and wheels by hand.', 1923, ['Carpentry', 'Vehicles and Transport']],
  ['purchase-practical-masonry', 'purchase-practical-masonry-1904.pdf', 'practicalmasonry00purciala', 'practicalmasonry00purciala.pdf', 'Practical Masonry: A Guide to the Art of Stone Cutting (William R. Purchase, 1904)', 'Setting out, cutting and laying stone: walls, arches, stairs and vaults.', 1904, ['Masonry']],
  ['gillmore-limes-mortars', 'gillmore-limes-mortars-1874.pdf', 'treatispractical00gillrich', 'treatispractical00gillrich.pdf', 'Practical Treatise on Limes, Hydraulic Cements, and Mortars (Q. A. Gillmore, 1874)', 'Burning, slaking and mixing lime, and making mortars that set and last.', 1874, ['Masonry']],
  ['dobson-bricks-tiles', 'dobson-bricks-tiles-1882.pdf', 'rudimentarytreat00dobsrich', 'rudimentarytreat00dobsrich.pdf', 'A Rudimentary Treatise on the Manufacture of Bricks and Tiles (Edward Dobson, 1882)', 'Finding brick earth, tempering, molding, drying and burning bricks and tiles.', 1882, ['Masonry', 'Pottery']],
  ['halsted-barn-plans', 'halsted-barn-plans-1886.pdf', 'barnplansoutbuil00halsrich', 'barnplansoutbuil00halsrich.pdf', 'Barn Plans and Outbuildings (Byron D. Halsted)', 'Framed barns, sheds, corn cribs, smokehouses, root cellars and ice houses, with plans.', 1886, ['Carpentry', 'Farming and Animal Care']],
  ['hodgson-modern-carpentry', 'hodgson-modern-carpentry-1902.pdf', 'cu31924015344421', 'cu31924015344421.pdf', 'Modern Carpentry: A Practical Manual (Fred T. Hodgson, 1902)', 'Framing, roofs, stairs and joinery with the steel square, for the working carpenter.', 1902, ['Carpentry']],
  ['edgar-roof-coverings', 'fb-1751-roof-coverings-1935.pdf', 'CAT87205271', 'farmbul1751.pdf', 'Roof Coverings for Farm Buildings and Their Repair (USDA Farmers\' Bulletin 1751, 1935)', 'Shingles, slate, metal and roll roofing: laying them and mending leaks.', 'gov', ['Carpentry']],
  ['senner-heating-farm-home', 'fb-1698-heating-farm-home-1933.pdf', 'CAT87203879', 'farmbul1698.pdf', 'Heating the Farm Home (USDA Farmers\' Bulletin 1698, 1933)', 'Stoves, furnaces and chimneys: choosing, placing and running them safely.', 'gov', ['Fire, Heat and Light']],
  ['corbett-ice-houses', 'fb-475-ice-houses-1911.pdf', 'CAT87202665', 'farmbul0475.pdf', 'Ice Houses (USDA Farmers\' Bulletin 475, 1911)', 'Building an ice house, cutting and packing ice, and keeping it through summer.', 'gov', ['Food Preservation', 'Carpentry']],
  ['evans-young-millwright', 'evans-young-millwright-1850.pdf', 'youngmillwrightm01evan', 'youngmillwrightm01evan_bw.pdf', 'The Young Mill-Wright and Miller\'s Guide (Oliver Evans; 1850 edition)', 'Water power, water wheels and grist mills: the classic American millwright\'s manual.', 1850, ['Power and Energy', 'Milling and Baking']],
  ['powell-windmills', 'powell-windmills-1910.pdf', 'windmillsandwin00powegoog', 'windmillsandwin00powegoog.pdf', 'Windmills and Wind Motors: How to Build and Run Them (F. E. Powell, 1910)', 'Building small windmills to pump water and make power.', 1910, ['Power and Energy']],
  ['klar-wood-distillation', 'klar-wood-distillation-1925.pdf', 'technologyofwood00klaruoft', 'technologyofwood00klaruoft.pdf', 'The Technology of Wood Distillation (Max Klar, 1925)', 'Charcoal making in kilns and retorts, and the tar, vinegar and spirit that come with it.', 1925, ['Fire, Heat and Light', 'General Workshop']],
  ['brannt-soap-candles', 'brannt-soap-candles-1888.pdf', 'practicaltreatis00bran', 'practicaltreatis00bran.pdf', 'A Practical Treatise on the Manufacture of Soap and Candles (W. T. Brannt, 1888)', 'Rendering fat, making lye and soap, and dipping and molding candles.', 1888, ['Candle and Soap']],
  ['knight-modern-seamanship', 'knight-modern-seamanship-1901.pdf', 'modernseamanship00kniguoft', 'modernseamanship00kniguoft_bw.pdf', 'Modern Seamanship (Austin M. Knight, 1901)', 'The Navy\'s classic on boats, rigging, anchors, knots, handling a vessel and the rules of the road.', 1901, ['Navigation and Outdoor Skills', 'Vehicles and Transport']],
  ['bowditch-navigator', 'bowditch-american-practical-navigator-1914.pdf', 'americanpracnavi00bowdrich', 'americanpracnavi00bowdrich_bw.pdf', 'American Practical Navigator (Nathaniel Bowditch; U.S. Hydrographic Office, 1914)', 'Navigation by chart, compass, log and the stars, with the tables to work it.', 'gov', ['Navigation and Outdoor Skills']],
  ['rowe-bookkeeping', 'rowe-bookkeeping-1910.pdf', 'bookkeepingaccou00rowerich', 'bookkeepingaccou00rowerich_bw.pdf', 'Bookkeeping and Accountancy (H. M. Rowe, 1910)', 'Double-entry bookkeeping from the first journal entry to the balance sheet.', 1910, ['Money, Records and Trade']],
  ['newell-games-songs', 'newell-games-songs-1884.pdf', 'gamessongsofamer00newerich', 'gamessongsofamer00newerich_bw.pdf', 'Games and Songs of American Children (William Wells Newell, 1884)', 'Singing games, counting-out rhymes and play-party games, with their tunes.', 1884, ['Games, Sport and Fitness', 'Music']],
  ['rickaby-general-metaphysics', 'rickaby-general-metaphysics-1921.pdf', 'generalmetaphys00rickuoft', 'generalmetaphys00rickuoft.pdf', 'General Metaphysics (John Rickaby, S.J.; Stonyhurst Philosophical Series)', 'Being, its properties and the causes: Scholastic first philosophy for the student.', 1921, ['Thinking and Problem Solving']],
  ['boedder-natural-theology', 'boedder-natural-theology-1891.pdf', 'naturaltheology00boeduoft', 'naturaltheology00boeduoft.pdf', 'Natural Theology (Bernard Boedder, S.J., 1891; Stonyhurst Philosophical Series)', 'What reason can prove of God\'s existence and nature, and of providence and evil.', 1891, ['Faith and Contemplation', 'Thinking and Problem Solving']],
  ['aquinas-of-god-and-his-creatures', 'aquinas-of-god-and-his-creatures-1905.pdf', 'OfGodAndHisCreatures', 'OfGodAndHisCreatures.pdf', 'Of God and His Creatures: the Summa Contra Gentiles (St Thomas Aquinas; tr. Joseph Rickaby, 1905)', 'St Thomas\'s case for the faith from reason alone, abridged and annotated.', 1905, ['Faith and Contemplation', 'Thinking and Problem Solving']],
  ['faraday-chemical-history-candle', 'faraday-chemical-history-candle-1861.pdf', 'courseofsixlectu00fara', 'courseofsixlectu00fara_bw.pdf', 'The Chemical History of a Candle (Michael Faraday, 1861)', 'Six lectures to young people that teach combustion, air and water through one candle.', 1861, ['Science and Nature Study', 'Candle and Soap']],
  ['comstock-nature-study', 'comstock-handbook-nature-study-1911.pdf', 'handbookofnature00coms', 'handbookofnature00coms_bw.pdf', 'Handbook of Nature-Study (Anna Botsford Comstock, 1911)', 'Birds, insects, plants, trees, rocks, weather and sky, for parents teaching children outdoors.', 1911, ['Science and Nature Study', 'Teaching and Learning']],
  ['white-natural-history-selborne', 'white-natural-history-selborne-1890.pdf', 'naturalhistoryof1890whit', 'naturalhistoryof1890whit_bw.pdf', 'The Natural History of Selborne (Gilbert White; 1890 edition)', 'A country parson\'s letters on the birds, animals, weather and seasons of one English parish.', 1890, ['Science and Nature Study']],
  ['hicks-aristotle-de-anima', 'hicks-aristotle-de-anima-1907.pdf', 'aristotledeanima005947mbp', 'aristotledeanima005947mbp.pdf', 'Aristotle, De Anima (On the Soul), tr. R. D. Hicks (1907)', 'Aristotle on the soul as the life of the body: nutrition, sensation and mind.', 1907, ['Thinking and Problem Solving', 'Mind and Wellbeing']],
  ['maher-psychology', 'maher-psychology-1903.pdf', 'psychologyempiri00maherich', 'psychologyempiri00maherich.pdf', 'Psychology: Empirical and Rational (Michael Maher, S.J., 1903; Stonyhurst Philosophical Series)', 'The Scholastic study of the soul joined with the experimental psychology of its day.', 1903, ['Mind and Wellbeing', 'Thinking and Problem Solving']],
  // Study and the schools (author, 2026-11-24): medieval counsel and Catholic teachers, and the
  // alternatives to the Prussian drill-school model that suit how people learn and remember.
  ['lacordaire-letters-young-men', 'lacordaire-letters-young-men-1871.pdf', 'letterstoyoungme00laco', 'letterstoyoungme00laco_bw.pdf', 'Letters to Young Men (Henri-Dominique Lacordaire, O.P.; 1871 edition)', 'The restorer of the Dominicans in France writes to young men on faith, study, character and the use of their years.', 1871, ['Teaching and Learning', 'Faith and Contemplation']],
  ['pius-xi-christian-education', 'pius-xi-christian-education-of-youth-1929.pdf', 'christianeducati00pius', 'christianeducati00pius.pdf', 'Christian Education of Youth: Divini Illius Magistri (Pope Pius XI, 1929)', 'The encyclical on education: the rights of the family, the Church and the state, and the whole formation of the child.', 1929, ['Teaching and Learning', 'Faith and Contemplation']],
  ['drane-christian-schools-scholars', 'drane-christian-schools-scholars-1881.pdf', 'christianschools00dranuoft', 'christianschools00dranuoft.pdf', 'Christian Schools and Scholars (Augusta Theodosia Drane; 1881 edition)', 'A history of Christian education from the Fathers through the monastic, cathedral and university schools to the Council of Trent.', 1881, ['Teaching and Learning']],
  ['walsh-education-how-old-the-new', 'walsh-education-how-old-the-new-1910.pdf', 'educationhowold02walsgoog', 'educationhowold02walsgoog.pdf', 'Education: How Old the New (James J. Walsh, 1910)', 'A Catholic physician shows that the medieval schools and universities taught well what "new" education claims to have discovered.', 1910, ['Teaching and Learning']],
  ['willmann-science-education-1', 'willmann-science-education-1-1921.pdf', 'scienceofeducati01williala', 'scienceofeducati01williala_bw.pdf', 'The Science of Education, Volume I (Otto Willmann; tr. 1921)', 'The great Catholic German educationist on education as passing on a culture, from the ancients through the medieval schools.', 1921, ['Teaching and Learning']],
  ['willmann-science-education-2', 'willmann-science-education-2-1921.pdf', 'scienceofeducati02williala', 'scienceofeducati02williala.pdf', 'The Science of Education, Volume II (Otto Willmann; tr. 1921)', 'What to teach and how: the content of learning, the order of studies and the formation of the will.', 1921, ['Teaching and Learning']],
  ['shields-philosophy-education', 'shields-philosophy-education-1917.pdf', 'philosophyofeduc00shieuoft', 'philosophyofeduc00shieuoft.pdf', 'Philosophy of Education (Thomas Edward Shields, Catholic University of America, 1917)', 'A Catholic account of how a child learns, written against drill and cramming, by the founder of Catholic teacher training in America.', 1917, ['Teaching and Learning']],
  ['spalding-means-ends-education', 'spalding-means-ends-education-1903.pdf', 'meansendsofeduca00spaluoft', 'meansendsofeduca00spaluoft.pdf', 'Means and Ends of Education (Bishop John Lancaster Spalding)', 'Essays on education as the making of character and mind, not the filling of a memory.', 1903, ['Teaching and Learning']],
  ['mason-home-education', 'mason-home-education-1886.pdf', 'cu31924031757283', 'cu31924031757283.pdf', 'Home Education (Charlotte M. Mason, 1886)', 'Lectures to parents: short lessons, living books, narration (telling back what was read), habit and outdoor nature study.', 1886, ['Teaching and Learning', 'Caregiving']],
  ['montessori-method', 'montessori-method-1912.pdf', 'cu31924032538500', 'cu31924032538500.pdf', 'The Montessori Method (Maria Montessori; English 1912)', 'The Catholic physician\'s method for young children: prepared materials, freedom within order, and the senses trained before the abstract.', 1912, ['Teaching and Learning', 'Caregiving']],
  ['jeans-conciliation-arbitration', 'jeans-conciliation-arbitration-1894.pdf', 'conciliationarbi00jeanuoft', 'conciliationarbi00jeanuoft_bw.pdf', 'Conciliation and Arbitration in Labour Disputes (J. Stephen Jeans, 1894)', 'How boards of conciliation and arbitration settled disputes between masters and men in Britain, Europe and America, and why they worked.', 1894, ['Leadership, Planning and Community', 'Money, Records and Trade']],
  ['cohen-commercial-arbitration', 'cohen-commercial-arbitration-1918.pdf', 'commercialarbitr00cohe', 'commercialarbitr00cohe_bw.pdf', 'Commercial Arbitration and the Law (Julius Henry Cohen, 1918)', 'Settling trade disputes by agreed arbitration instead of lawsuits: its history from the merchant guilds, and how to do it.', 1918, ['Money, Records and Trade', 'Leadership, Planning and Community']],
  ['morse-law-arbitration-award', 'morse-law-arbitration-award-1872.pdf', 'cu31924020139121', 'cu31924020139121.pdf', 'The Law of Arbitration and Award (John T. Morse, 1872)', 'The American law of arbitration: agreeing to submit a dispute, choosing arbitrators, hearings and the award.', 1872, ['Money, Records and Trade', 'Leadership, Planning and Community']],
  ['kephart-camping-woodcraft', 'kephart-camping-woodcraft-1921.pdf', 'campingwoodcraft00kephrich', 'campingwoodcraft00kephrich_bw.pdf', 'Camping and Woodcraft (Horace Kephart)', 'The classic American woods manual: shelter, fire, food, axe work, travel and getting lost.', 1921, ['Navigation and Outdoor Skills', 'Foraging and Wild Food', 'Fire, Heat and Light']],
  // Batch G (author, 2026-11-25): defense and intelligence, kept to defending,
  // rescuing and subduing; foundations of attack where they serve those. Nothing
  // on making firearms or explosives. The OSINT manual ATP 2-22.9 is left out:
  // the only copy online is a redacted restricted edition, not one cleared for release.
  ['baden-powell-spy', 'baden-powell-my-adventures-as-a-spy-1915.txt', 'myadventuresasas15715gut', '15715.txt', 'My Adventures as a Spy (Robert Baden-Powell, 1915)', 'Observing, disguising, reading a man\'s character from small signs, and keeping one\'s own counsel, from the founder of Scouting.', 1915, ['Strategy, Logistics and Intelligence', 'Security and Protection']],
  ['jomini-art-of-war', 'jomini-art-of-war-1862.txt', 'theartofwar13549gut', '13549.txt', 'The Art of War (Baron de Jomini; Mendell and Craighill translation, 1862)', 'Strategy by principle: bases, lines of operation, interior lines, and logistics, the word Jomini gave to war.', 1862, ['Strategy, Logistics and Intelligence']],
  ['infantry-in-battle', 'fmfrp-12-2-infantry-in-battle-1988.pdf', 'fmfrp-12-2-infantry-in-battle-1988', 'FMFRP 12-2 Infantry In Battle  1988.pdf', 'Infantry in Battle (U.S. Army Infantry School, 1939; Marine Corps reissue FMFRP 12-2, 1988)', 'Small-unit actions from the First World War, each with its lesson: surprise, simple orders, terrain, and acting when plans fail.', 'gov', ['Strategy, Logistics and Intelligence', 'Leadership, Planning and Community'], { license: 'Public domain (U.S. government work: written by officers of the Army Infantry School under George C. Marshall; this copy is the Marine Corps reissue, FMFRP 12-2). The 1939 commercial printing carried an Infantry Journal copyright notice, so that printing is not used.' }],
  ['fm-2-22-3', 'fm-2-22-3-humint-2006.pdf', 'fm-2-22.3-human-intelligence-collector-operations', 'FM 2-22.3  Human Intelligence Collector Operations.pdf', 'FM 2-22.3 Human Intelligence Collector Operations (Army, 2006)', 'Gathering information from people lawfully: planning, approaches, judging what is said, and the limits the law of war sets.', 'gov', ['Strategy, Logistics and Intelligence']],
  ['fm-5-103', 'fm-5-103-survivability-1985.pdf', 'fm-5-103-survivability-1985', 'FM 5-103 Survivability  1985.pdf', 'FM 5-103 Survivability (Army, 1985)', 'Protecting people and places: fighting positions, cover from fire and blast, obstacles, and camouflage.', 'gov', ['Strategy, Logistics and Intelligence', 'Security and Protection']],
  ['fm-3-06-11', 'fm-3-06-11-urban-terrain-2002.pdf', 'fm-3-06.11-combined-arms-operations-in-urban-terrain-2002', 'FM 3-06.11 Combined Arms Operations In Urban Terrain 2002.pdf', 'FM 3-06.11 Combined Arms Operations in Urban Terrain (Army, 2002)', 'Moving through a town, entering and clearing buildings, defending a block, and getting civilians out safely.', 'gov', ['Strategy, Logistics and Intelligence']],
  ['fm-3-19-15', 'fm-3-19-15-civil-disturbance-2005.pdf', 'fm-3-19.15-civil-disturbance-operations-2005', 'FM 3-19.15 Civil Disturbance Operations  2005.pdf', 'FM 3-19.15 Civil Disturbance Operations (Army, 2005)', 'Controlling a crowd with the least force: formations, talking first, the use-of-force continuum and its legal limits.', 'gov', ['Strategy, Logistics and Intelligence', 'Security and Protection']],
  ['jp-3-50', 'jp-3-50-personnel-recovery-2015.pdf', 'personnel-recovery-jp-3-50', 'Personnel Recovery JP 3-50.pdf', 'JP 3-50 Personnel Recovery (Joint Chiefs of Staff, 2015)', 'Bringing home people who are cut off, missing or held: report, locate, support, recover and reintegrate.', 'gov', ['Strategy, Logistics and Intelligence']],
  ['thorpe-pure-logistics', 'thorpe-pure-logistics-1917.pdf', 'purelogistics00thor', 'purelogistics00thor.pdf', 'Pure Logistics: The Science of War Preparation (George C. Thorpe, 1917)', 'How forces are supplied, moved and kept: logistics as the third part of war beside strategy and tactics.', 'gov', ['Strategy, Logistics and Intelligence'], { license: 'Public domain (published 1917; this copy is the National Defense University Press reprint, a U.S. government work)' }],
  ['pope-bow-and-arrow', 'pope-hunting-bow-arrow-1923.txt', 'huntingwiththebo08084gut', '8hbow10.txt', 'Hunting with the Bow and Arrow (Saxton Pope, 1923)', 'Making a bow, arrows and strings by hand, shooting well, and hunting with them, as Pope learned from Ishi.', 1923, ['Security and Protection', 'Hunting, Trapping and Fishing']],
  // Electronics and programming: openly licensed modern books (CC BY, CC BY-SA, Design
  // Science License), which allow copying and selling with credit; never "non-commercial".
  ['kuphaldt-circuits-dc', 'kuphaldt-electric-circuits-1-dc.pdf', 'tony-kuphaldt-lessons-in-electric-circuits-volume-1-of-6-dc-dc', 'tony kuphaldt - Lessons In Electric Circuits, Volume 1 of 6 - DC - DC.pdf', 'Lessons in Electric Circuits, Volume I: DC (Tony R. Kuphaldt)', 'Voltage, current and resistance, Ohm\'s law, series and parallel circuits, meters and batteries, plainly taught.', 'open', ['Computers and Electronics', 'Electrical'], { license: 'Design Science License (free to copy, change and distribute, with credit); © 2000-2015 Tony R. Kuphaldt, Open Book Project' }],
  ['kuphaldt-circuits-digital', 'kuphaldt-electric-circuits-4-digital.pdf', 'tony-kuphaldt-lessons-in-electric-circuits-volume-4-of-6-digital-digi', 'tony kuphaldt - Lessons In Electric Circuits, Volume 4 of 6 - Digital - DIGI.pdf', 'Lessons in Electric Circuits, Volume IV: Digital (Tony R. Kuphaldt)', 'Numbers in binary, logic gates, flip-flops, counters and memory: how a computer\'s circuits work.', 'open', ['Computers and Electronics'], { license: 'Design Science License (free to copy, change and distribute, with credit); © Tony R. Kuphaldt, Open Book Project' }],
  ['sicp', 'sicp-2nd-edition.pdf', 'sicp_ed2', 'sicp-texinfo.pdf', 'Structure and Interpretation of Computer Programs, 2nd ed. (Abelson and Sussman, 1996)', 'Programming from first principles: procedures, data, state and interpreters, the MIT introductory course.', 'open', ['Computers and Electronics', 'Thinking and Problem Solving'], { license: 'Creative Commons Attribution-ShareAlike 4.0 International (CC BY-SA 4.0); © Harold Abelson and Gerald Jay Sussman, MIT Press; this typeset is an adaptation under the same license' }],
  ['erickson-algorithms', 'erickson-algorithms-2019.pdf', 'Algorithms-Jeff-Erickson', 'Algorithms-JeffE.pdf', 'Algorithms (Jeff Erickson, 2019)', 'Solving problems step by step and proving it works: recursion, searching, graphs and shortest paths.', 'open', ['Computers and Electronics', 'Thinking and Problem Solving'], { license: 'Creative Commons Attribution 4.0 International (CC BY 4.0); © Jeff Erickson' }],
  // Batch G follow-ups (author, 2026-11-25). The eight principles: one or two books each.
  ['ashby-introduction-cybernetics', 'ashby-introduction-cybernetics-1956.pdf', null, null, 'An Introduction to Cybernetics (W. Ross Ashby, 1956)', 'Systems explained step by step with plain algebra: feedback, stability, regulation, and the law of requisite variety (only variety can control variety).', 1956, ['Thinking and Problem Solving', 'Leadership, Planning and Community'], { url: 'http://pespmc1.vub.ac.be/books/IntroCyb.pdf', source: 'Principia Cybernetica Web, with permission of the Ashby estate', commercial_ok: false, license: '© 1956, 1999 The Estate of W. Ross Ashby. Non-profit reproduction and distribution for educational and research reasons is permitted, with this copyright statement included (Principia Cybernetica Web edition). A sold edition must leave it out.' }],
  ['nist-community-resilience-1', 'nist-sp-1190-community-resilience-v1-2016.pdf', null, null, 'Community Resilience Planning Guide for Buildings and Infrastructure Systems, Volume I (NIST Special Publication 1190, 2016)', 'How a town plans to keep and regain what it depends on after a disaster: social needs first, then the buildings, power, water and roads that serve them, with recovery-time goals.', 'gov', ['Leadership, Planning and Community', 'Thinking and Problem Solving'], { url: 'https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.1190v1.pdf', source: 'National Institute of Standards and Technology' }],
  ['seneca-moral-essays-1', 'seneca-moral-essays-1-basore-1928.pdf', 'moralessayswithe01seneuoft', 'moralessayswithe01seneuoft.pdf', 'Moral Essays, Volume I (Seneca; Latin and English, tr. John W. Basore, 1928)', 'On Providence ("fire tests gold, misfortune brave men"), On Firmness, and On Anger: the Stoic case that hardship, rightly met, makes a person stronger.', 1928, ['Mind and Wellbeing', 'Faith and Contemplation']],
  ['mcnabb-church-and-land', 'mcnabb-church-and-land-1926.pdf', 'churchland0000vinc', 'churchland0000vinc.pdf', 'The Church and the Land (Vincent McNabb, O.P., 1926)', 'The Dominican distributist\'s call back to the land: families owning and working small farms, and the Church\'s teaching behind it.', 1926, ['Leadership, Planning and Community', 'Farming and Animal Care', 'Faith and Contemplation']],
  ['ryan-distributive-justice', 'ryan-distributive-justice-1916.pdf', 'distributivejust00ryaniala', 'distributivejust00ryaniala_bw.pdf', 'Distributive Justice (John A. Ryan, 1916)', 'A Catholic priest-economist on what is owed to landowners, capitalists, employers and workers, and how to widen ownership.', 1916, ['Leadership, Planning and Community', 'Money, Records and Trade']],
  ['clements-plant-succession', 'clements-plant-succession-1916.pdf', 'cu31924000531818', 'cu31924000531818_bw.pdf', 'Plant Succession: An Analysis of the Development of Vegetation (Frederic E. Clements, 1916)', 'How bare or burned ground returns to grass, brush and forest in stages: the founding study of ecological succession and disturbance.', 1916, ['Science and Nature Study', 'Gardening and Seed', 'Foraging and Wild Food']],
  ['cooley-social-organization', 'cooley-social-organization-1910.pdf', 'socialorganizat00cool', 'socialorganizat00cool.pdf', 'Social Organization: A Study of the Larger Mind (Charles Horton Cooley, 1909)', 'The primary groups (family, neighbors, play-group) where people learn loyalty and fellowship, and how they tie into the wider society.', 1909, ['Leadership, Planning and Community']],
  ['moreno-who-shall-survive', 'moreno-who-shall-survive-1934.pdf', 'whoshallsurviven00jlmo', 'whoshallsurviven00jlmo.pdf', 'Who Shall Survive? A New Approach to the Problem of Human Interrelations (J. L. Moreno, 1934)', 'The first social network maps (sociograms): who chooses whom, the isolated and the central, and how a group\'s web of ties shapes its life.', 1934, ['Leadership, Planning and Community', 'Mind and Wellbeing'], { license: 'Public domain in the U.S. (published in the U.S. in 1934; no copyright renewal found in the 1961-62 renewal records)' }],
  ['poincare-science-method', 'poincare-science-method-1914.pdf', 'sciencemethod00poinuoft', 'sciencemethod00poinuoft_bw.pdf', 'Science and Method (Henri Poincaré, tr. Francis Maitland, 1914)', 'Chance and its limits: how a tiny difference at the start can make a great one at the end, so that prediction becomes impossible. The first account of what is now called chaos.', 1914, ['Thinking and Problem Solving', 'Science and Nature Study']],
  ['cournot-theory-of-wealth', 'cournot-theory-of-wealth-1897.pdf', 'bub_gb_AGoGpyJY_SAC', 'bub_gb_AGoGpyJY_SAC.pdf', 'Researches into the Mathematical Principles of the Theory of Wealth (Augustin Cournot, 1838; tr. Nathaniel T. Bacon, 1897)', 'Two sellers each choosing what is best given the other\'s choice: the first worked example of what game theory now calls an equilibrium.', 1897, ['Money, Records and Trade', 'Thinking and Problem Solving']],
  // Moral theology before the Council. Prümmer's Handbook in English is still under copyright
  // (Shelton's translation, Cork, 1956), so the Koch-Preuss Handbook stands in its place.
  ['koch-preuss-moral-theology-1', 'koch-preuss-moral-theology-1-1918.pdf', 'moraltheology01kochuoft', 'moraltheology01kochuoft.pdf', 'A Handbook of Moral Theology, Volume I: Introduction (Antony Koch, adapted by Arthur Preuss, 1918)', 'The standard Catholic manual in English before the Council. Volume I: law, conscience and the moral act.', 1918, ['Faith and Contemplation']],
  ['koch-preuss-moral-theology-2', 'koch-preuss-moral-theology-2-1918.pdf', 'moraltheology02kochuoft', 'moraltheology02kochuoft.pdf', 'A Handbook of Moral Theology, Volume II: Sin and the Means of Grace (Koch-Preuss, 1918)', 'Sin, its kinds and causes, temptation, and the means of grace.', 1918, ['Faith and Contemplation']],
  ['koch-preuss-moral-theology-3', 'koch-preuss-moral-theology-3-1919.pdf', 'moraltheology03kochuoft', 'moraltheology03kochuoft.pdf', 'A Handbook of Moral Theology, Volume III: Man\'s Duties to Himself (Koch-Preuss, 1919)', 'Care of soul, body and life: the duties a person owes to himself.', 1919, ['Faith and Contemplation']],
  ['koch-preuss-moral-theology-4', 'koch-preuss-moral-theology-4-1921.pdf', 'handbookofmoralt0004koch', 'handbookofmoralt0004koch.pdf', 'A Handbook of Moral Theology, Volume IV: Man\'s Duties to God (Koch-Preuss, 1921)', 'Faith, hope, charity and the virtue of religion: prayer, vows, oaths and worship.', 1921, ['Faith and Contemplation']],
  ['koch-preuss-moral-theology-5', 'koch-preuss-moral-theology-5-1924.pdf', 'bwb_C0-BOH-771_5', 'bwb_C0-BOH-771_5.pdf', 'A Handbook of Moral Theology, Volume V: Man\'s Duties to His Fellow-Men (Koch-Preuss, 1924)', 'Justice and charity toward neighbors: property, contracts, restitution, family and the state.', 1924, ['Faith and Contemplation', 'Leadership, Planning and Community']],
  // Prayer books, deliverance and feasts: Catholic, before the Council.
  ['raccolta-1910', 'raccolta-1910.pdf', 'theraccoltaorcol00unknuoft', 'theraccoltaorcol00unknuoft.pdf', 'The Raccolta, or Collection of Indulgenced Prayers and Good Works (Sacred Penitentiary; Burns and Oates, 1910)', 'The Church\'s official book of indulgenced prayers: to the Holy Trinity, Our Lord, Our Lady, St Michael and the saints, for the dying and the dead.', 1910, ['Faith and Contemplation']],
  ['garden-of-the-soul', 'challoner-garden-of-the-soul-1843.pdf', 'TheGardenOfTheSoul1843', 'TheGardenOfTheSoul1843.pdf', 'The Garden of the Soul (Bishop Richard Challoner; 1843 edition)', 'The prayer book of English-speaking Catholics for two centuries: morning and night prayers, the Mass, confession, Communion and devotions.', 1843, ['Faith and Contemplation']],
  ['roman-missal-laity', 'roman-missal-for-the-laity-c1914.pdf', 'romanmissaladapt00unknuoft', 'romanmissaladapt00unknuoft.pdf', 'The Roman Missal Adapted to the Use of the Laity (rubrics of Pope St Pius X, 1913; printed c. 1914-1920)', 'Every Mass of the year in Latin and English for the faithful in the pews, with the calendar of saints and a collection of prayers.', 1920, ['Faith and Contemplation'], { license: 'Public domain in the U.S. (printed in England c. 1914-1920, before 1931)' }],
  ['rituale-romanum-1903', 'rituale-romanum-1903.pdf', 'ritualeromanum00cath', 'ritualeromanum00cath.pdf', 'Rituale Romanum (Pustet, 1903), in Latin', 'The Church\'s book of rites: the sacraments, the blessings of persons, homes, fields and things, and the rite of exorcism.', 1903, ['Faith and Contemplation']],
  ['lambing-sacramentals', 'lambing-sacramentals-1892.pdf', 'thesacramentalso00lambuoft', 'thesacramentalso00lambuoft.pdf', 'The Sacramentals of the Holy Catholic Church (A. A. Lambing, 1892)', 'Holy water, blessed candles, the sign of the cross, scapulars, medals and blessings: what each is and how the Church uses them against evil.', 1892, ['Faith and Contemplation']],
  ['theiler-holy-water', 'theiler-holy-water-1909.pdf', 'holywateranditss00theiuoft', 'holywateranditss00theiuoft.pdf', 'Holy Water and Its Significance for Catholics (Henry Theiler, 1909)', 'The blessing of water, its meaning, and its daily use in the home for protection and grace.', 1909, ['Faith and Contemplation']],
  ['butler-lives-saints-1894', 'butler-lives-saints-1894.pdf', 'livesofsaintswith00butl', 'livesofsaintswith00butl_bw.pdf', 'Lives of the Saints, with Reflections for Every Day in the Year (Alban Butler; Benziger, 1894)', 'A saint for each day of the year, from Butler\'s great Lives, each with a short reflection.', 1894, ['Faith and Contemplation']],
  ['sullivan-externals', 'sullivan-externals-catholic-church-1919.pdf', 'ExternalsOfTheCatholicChurch', 'ExternalsOfTheCatholicChurch.pdf', 'The Externals of the Catholic Church (John F. Sullivan, 1919)', 'The Church\'s visible life explained: the feasts and seasons, vestments, sacramentals, devotions, and the customs that go with them.', 1919, ['Faith and Contemplation']],
  // Erasmus on study: De Ratione Studii and De Pueris Instituendis in English.
  ['erasmus-aim-method-education', 'woodward-erasmus-aim-method-education-1904.pdf', 'desideriuserasmu00woodiala', 'desideriuserasmu00woodiala_bw.pdf', 'Desiderius Erasmus Concerning the Aim and Method of Education (W. H. Woodward, 1904)', 'Erasmus\'s plan of study (De Ratione Studii) and his treatise on teaching children (De Pueris Instituendis) in English, with Woodward\'s account of his method.', 1904, ['Teaching and Learning']],
  // Hand-test round (author, 2026-11-25): the Vulgate, the old Holy Week and the 1962 Missal,
  // Prümmer himself in Latin (the English Handbook translates his Vademecum), and Butler's feasts.
  ['vulgate-clementine-1914', 'vulgate-clementine-hetzenauer-1914.pdf', 'bibliasacravulga00helzuoft', 'bibliasacravulga00helzuoft_bw.pdf', 'Biblia Sacra Vulgatae Editionis (the Clementine Vulgate; ed. Michael Hetzenauer, 1914), in Latin', 'The Latin Bible of the Church, as revised under Popes Sixtus V and Clement VIII: the text the Douay-Rheims translates.', 1914, ['Faith and Contemplation']],
  ['holy-week-book-1913', 'holy-week-book-1913.pdf', 'holyweekbook', 'wu.89072691017-1524971745.pdf', 'The Holy Week Book, from the Roman Missal and Breviary as Reformed by Pope Pius X (1913)', 'Palm Sunday to Easter in Latin and English as kept before the 1955 reform: Tenebrae, the Mass of the Presanctified, and the full Easter Vigil on Holy Saturday morning.', 1913, ['Faith and Contemplation']],
  ['missale-romanum-1962', 'missale-romanum-1962.pdf', 'missale-romanum-1962-cmaa-musica-sacra.com-missale-62', 'Missale_Romanum_1962-CMAA-MusicaSacra.com-(missale62).pdf', 'Missale Romanum (typical edition of 1962), in Latin', 'The Roman Missal of Pope St John XXIII with the 1960 Code of Rubrics: the Missal of the traditional Latin Mass as celebrated today.', 1962, ['Faith and Contemplation', 'Music'], { source: 'Scan shared freely by the Church Music Association of America (musicasacra.com), via the Internet Archive', commercial_ok: false, license: 'A Vatican typical edition of 1962. Its decree (Sacred Congregation of Rites, 23 June 1962) declares it typical and allows it to be reproduced faithfully elsewhere; U.S. copyright status is not otherwise confirmed. Shared freely online by the Church Music Association of America. Kept in the free edition and marked not for sale.' }],
  ['prummer-vademecum-1921', 'prummer-vademecum-theologiae-moralis-1921.pdf', 'vademecumtheolog0000domi', 'vademecumtheolog0000domi.pdf', 'Vademecum Theologiae Moralis (Dominic M. Prümmer, O.P., 1921), in Latin', 'Prümmer\'s one-volume summary of moral theology after the 1917 Code of Canon Law: the book translated into English as his Handbook of Moral Theology.', 1921, ['Faith and Contemplation']],
  ['prummer-manuale-1', 'prummer-manuale-theologiae-moralis-1-1915.pdf', 'manualetheologia0001unse', 'manualetheologia0001unse.pdf', 'Manuale Theologiae Moralis, Volume I (Dominic M. Prümmer, O.P., 1915), in Latin', 'The full Dominican manual "according to the principles of St Thomas": human acts, law, conscience, sin and the virtues in general.', 1915, ['Faith and Contemplation']],
  ['prummer-manuale-2', 'prummer-manuale-theologiae-moralis-2-1915.pdf', 'manualetheologia0002domm', 'manualetheologia0002domm.pdf', 'Manuale Theologiae Moralis, Volume II (Dominic M. Prümmer, O.P., 1915), in Latin', 'The theological and cardinal virtues and the duties that follow from them, justice and contracts above all.', 1915, ['Faith and Contemplation']],
  ['prummer-manuale-3', 'prummer-manuale-theologiae-moralis-3-1915.pdf', 'manualetheologia03prum', 'manualetheologia03prum.pdf', 'Manuale Theologiae Moralis, Volume III (Dominic M. Prümmer, O.P., 1915), in Latin', 'The sacraments in moral practice, marriage at length, and the Church\'s censures.', 1915, ['Faith and Contemplation']],
  ['butler-moveable-feasts', 'butler-moveable-feasts-1839.pdf', 'TheMoveableFeastsFasts', 'TheMoveableFeastsFasts.pdf', 'The Moveable Feasts, Fasts and Other Annual Observances of the Catholic Church (Alban Butler; 1839 edition)', 'Sunday, Advent, Lent, Easter, the Rogation and Ember days and the other moveable observances: their history, meaning and how the faithful keep them.', 1839, ['Faith and Contemplation']],
  // In place of Sertillanges (author, 2026-11-25): the Catholic counsel on the life of study, in English.
  ['spalding-education-higher-life', 'spalding-education-higher-life-1890.pdf', 'educationandhigh00spaluoft', 'educationandhigh00spaluoft_bw.pdf', 'Education and the Higher Life (Bishop John Lancaster Spalding, 1890)', 'The Bishop of Peoria on the life of the mind as a calling: self-culture, reading, solitude, and work done for God and not for gain.', 1890, ['Teaching and Learning', 'Faith and Contemplation']],
  ['azarias-books-and-reading', 'azarias-books-and-reading-1901.pdf', 'booksreading00azarrich', 'booksreading00azarrich_bw.pdf', 'Books and Reading (Brother Azarias, F.S.C.; 1901 edition)', 'A Christian Brother on how to read: choosing books, reading slowly and with a pen, and making a few great books one\'s own.', 1901, ['Teaching and Learning', 'Books and Manuals']],
  // Round 4 (author, 2026-11-25): the two encyclicals the reader's notes cite; prudence and epikeia;
  // the open game theory text (downloaded by hand: Linfield's site refuses scripts).
  ['cotter-humani-generis', 'cotter-humani-generis-1951.pdf', 'cotter-hg-commentary', 'Humani Generis_text.pdf', 'Humani Generis: Latin Text and English Translation, with a Commentary (A. C. Cotter, S.J., Weston College, 1951)', 'Pope Pius XII\'s encyclical of 1950 against errors that undermine Catholic doctrine (evolution taken as the explanation of all things, polygenism, the "new theology"), in Latin and English, explained paragraph by paragraph.', 1951, ['Faith and Contemplation', 'Science and Nature Study'], { license: 'Public domain in the U.S. (published in the U.S. in 1951 by Weston College; no copyright renewal found in the 1978-1980 renewal records)' }],
  ['casti-connubii-1930', 'casti-connubii-aas-1930.pdf', 'sim_acta-apostolicae-sedis_1930-12-31_22_13', 'sim_acta-apostolicae-sedis_1930-12-31_22_13.pdf', 'Casti Connubii: On Christian Marriage (Pope Pius XI, 31 December 1930), in Latin, from the Acta Apostolicae Sedis', 'The encyclical on Christian marriage: its goods, the errors against it (divorce, contraception, eugenic sterilization), and its remedies. The official Latin text as first printed; the Holy See\'s English is at vatican.va.', 1930, ['Faith and Contemplation'], { source: 'Acta Apostolicae Sedis, vol. 22, no. 13 (31 December 1930), via the Internet Archive' }],
  ['aquinas-ethicus-1', 'rickaby-aquinas-ethicus-1-1896.pdf', 'MoralTeachingOfStThomasV1', 'MoralTeachingOfStThomasV1.pdf', 'Aquinas Ethicus: The Moral Teaching of St. Thomas, Volume I (tr. Joseph Rickaby, S.J., 1896)', 'The chief moral parts of the Summa in English: the last end, human acts, the passions, habits and the virtues in general.', 1896, ['Faith and Contemplation', 'Thinking and Problem Solving']],
  ['aquinas-ethicus-2', 'rickaby-aquinas-ethicus-2-1896.pdf', 'MoralTeachingOfStThomasV2', 'MoralTeachingOfStThomasV2.pdf', 'Aquinas Ethicus: The Moral Teaching of St. Thomas, Volume II (tr. Joseph Rickaby, S.J., 1896)', 'Prudence and its parts (II-II q. 47-56), justice, and "Of Equity": epikeia, keeping the intent of a law where its words fail (q. 120).', 1896, ['Faith and Contemplation', 'Thinking and Problem Solving', 'Leadership, Planning and Community']],
  ['riley-epikeia', 'riley-epikeia-1948.pdf', 'historynatureuse00rile', 'historynatureuse00rile.pdf', 'The History, Nature and Use of Epikeia in Moral Theology (Lawrence Joseph Riley, Catholic University of America, 1948)', 'When and how one may follow the lawgiver\'s intent rather than the letter of a law that, in an unforeseen case, would work harm: the virtue of epikeia from Aristotle and St Thomas to the moralists.', 1948, ['Faith and Contemplation', 'Leadership, Planning and Community'], { license: 'Public domain in the U.S. (published in the U.S. in 1948; no copyright renewal found in the 1975-1977 renewal records)' }],
  ['nordstrom-game-theory', 'nordstrom-introduction-game-theory-2020.pdf', null, null, 'Introduction to Game Theory: A Discovery Approach (Jennifer Firkins Nordstrom, 2020)', 'Game theory taught through games you play: strategies, payoffs, equilibria, the prisoner\'s dilemma, bargaining and fair division, with little algebra.', 2020, ['Thinking and Problem Solving', 'Games, Sport and Fitness', 'Money, Records and Trade'], { url: 'https://digitalcommons.linfield.edu/linfauth/83', local: 'data/source/Introduction to Game Theory_ A Discovery Approach.pdf', source: 'Linfield University, DigitalCommons@Linfield (downloaded by hand)', license: '© 2020 Jennifer Firkins Nordstrom. Creative Commons Attribution-ShareAlike 4.0 International (CC BY-SA 4.0): free to copy, change and sell with credit; a changed copy must carry the same license.' }],
  // Round 5 (author, 2026-11-25): a dictionary and thesaurus from before the modern
  // redefinitions, the Scholastics' terms and principles, and ancient and medieval sayings.
  // Every author was checked against the Index (docs/index-check.md): none is listed.
  ['webster-1913', 'webster-revised-unabridged-1913.txt', null, null, 'Webster\'s Revised Unabridged Dictionary (1913), text', 'About 100,000 English words with their meanings as the language used them in 1913, with pronunciation, word origins and many quotations.', 1913, ['Communication and Languages', 'Writing and Storytelling', 'Books and Manuals'], { url: 'https://archive.org/download/webstersunabridg29765gut/29765-8.txt', encoding: 'latin1', source: 'Project Gutenberg (eBook 29765), via archive.org', license: 'Public domain in the U.S. (published 1913). Project Gutenberg text; a sold edition must strip the Project Gutenberg header and license.' }],
  ['roget-mawson-1911', 'roget-mawson-thesaurus-1911.pdf', 'cu31924101212847', 'cu31924101212847.pdf', 'The New Roget\'s Thesaurus of English Words and Phrases (C. O. Sylvester Mawson, 1911)', 'Words grouped by idea, so the right word can be found from the thought: Roget\'s classic, enlarged in 1911.', 1911, ['Communication and Languages', 'Writing and Storytelling']],
  ['rickaby-scholasticism', 'rickaby-scholasticism-1908.pdf', 'scholasticism00rickuoft', 'scholasticism00rickuoft.pdf', 'Scholasticism (Joseph Rickaby, S.J., 1908)', 'A short account of the Scholastic way of thinking and its first principles: being, act and potency, matter and form, the soul, knowledge and the natural law.', 1908, ['Thinking and Problem Solving', 'Faith and Contemplation']],
  ['signoriello-lexicon', 'signoriello-lexicon-peripateticum-1906.pdf', 'SignorielloLexicon1906', 'Signoriello. Lexicon peripateticum philosophico-theologicum (1906).pdf', 'Lexicon Peripateticum Philosophico-Theologicum (Nunzio Signoriello, 1906), in Latin', 'The Scholastics\' terms, distinctions and axioms (effata), alphabetically, each explained: the dictionary of Scholastic definitions and principles.', 1906, ['Thinking and Problem Solving', 'Faith and Contemplation']],
  ['pegues-catechism-summa', 'pegues-catechism-of-the-summa-1922.pdf', 'catechismsumma00peguuoft', 'catechismsumma00peguuoft.pdf', 'Catechism of the Summa Theologica of St Thomas Aquinas, for the Use of the Faithful (Thomas Pègues, O.P.; tr. Aelred Whitacre, O.P., 1922)', 'The whole Summa in questions and answers in plain English: each concept of St Thomas defined and explained, question by question.', 1922, ['Faith and Contemplation', 'Teaching and Learning']],
  ['riley-latin-quotations', 'riley-dictionary-latin-quotations-1860.pdf', 'dictionaryoflati00rile_0', 'dictionaryoflati00rile_0.pdf', 'Dictionary of Latin Quotations, Proverbs, Maxims and Mottos, Classical and Medieval (H. T. Riley, 1860)', 'Thousands of Latin sayings from the ancients, the Fathers, the Schoolmen and the law, each with an English translation.', 1860, ['Communication and Languages', 'Writing and Storytelling']],
  ['publilius-syrus', 'publilius-syrus-moral-sayings-1856.pdf', 'moralsayingspub00lymagoog', 'moralsayingspub00lymagoog.pdf', 'The Moral Sayings of Publius Syrus, a Roman Slave (tr. Darius Lyman, 1856)', 'About a thousand one-line maxims of the first century BC on prudence, friendship, fortune and self-command, in Latin and English.', 1856, ['Mind and Wellbeing', 'Writing and Storytelling']],
  // Pioneer skills and the Depression years (author, 2026-11-30): placements approved as proposed.
  ['harding-deadfalls-snares', 'harding-deadfalls-snares-1907.pdf', 'deadfallssnaresb00harduoft', 'deadfallssnaresb00harduoft.pdf', 'Deadfalls and Snares (A. R. Harding, 1907)', 'Home-made traps from logs, boards, stones and cord: deadfalls, snares, toss poles and their triggers.', 1907, ['Hunting, Trapping and Fishing'], { skill: 'Snares and deadfalls' }],
  ['fb-1452-painting-farm', 'fb-1452-painting-farm-1925.pdf', 'CAT87205005', 'farmbul1452.pdf', 'Painting on the Farm (USDA Farmers\' Bulletin 1452, 1925)', 'Mixing and applying paint, and making whitewash that lasts, with the government formulas.', 'gov', ['Masonry', 'General Workshop'], { skill: 'Whitewashing and limewash' }],
  ['fb-669-fiber-flax', 'fb-669-fiber-flax-1915.pdf', 'CAT87203102', 'farmbul0669.pdf', 'Fiber Flax (USDA Farmers\' Bulletin 669, 1915)', 'Growing flax for its fiber: soil, sowing, pulling, retting and breaking it ready for spinning into linen.', 'gov', ['Textiles and Sewing', 'Farming and Animal Care'], { skill: 'Flax growing and linen' }],
  ['morris-ten-acres-enough', 'morris-ten-acres-enough-1864.pdf', 'tenacresenoughpr00morr', 'tenacresenoughpr00morr_bw.pdf', 'Ten Acres Enough (Edmund Morris, 1864)', 'How a very small farm was made to keep a large family: one household\'s land, labor and markets worked as a whole.', 1864, ['Gardening and Seed', 'Farming and Animal Care', 'Leadership, Planning and Community'], { skill: 'Homestead systems design' }],
  ['aunt-sammy-selections', 'aunt-sammy-selections.txt', null, null, 'Selections from Aunt Sammy\'s Radio Recipes and USDA Favorites (USDA)', 'Plain, thrifty American home cooking from the USDA\'s radio recipes of 1927 and 1931, with later USDA favorites.', 'gov', ['Cooking'], { skill: 'Thrift and making do', url: 'https://gutenberg.pglaf.org/6/5/3/7/65379/65379-0.txt', source: 'U.S. Department of Agriculture (Project Gutenberg)', license: 'Public domain (U.S. government work; a sold edition must strip the Project Gutenberg header and license)' }],
  ['fb-1757-diets-family-income', 'fb-1757-diets-family-income-1936.pdf', 'CAT87205828', 'farmbul1757.pdf', 'Diets to Fit the Family Income (USDA Farmers\' Bulletin 1757, 1936)', 'Depression-era food plans: how to feed a family well at four levels of cost, what to buy and how much.', 'gov', ['Cooking', 'Money, Records and Trade'], { skill: 'Thrift and making do' }],
  ['fb-1925-abc-mending', 'fb-1925-abc-mending-1942.pdf', 'CAT87203517', 'farmbul1925.pdf', 'ABC\'s of Mending (USDA Farmers\' Bulletin 1925, 1942)', 'Darning, patching and making clothes last: the government\'s guide from the years of making do.', 'gov', ['Textiles and Sewing'], { skill: 'Sewing and mending' }],
];

// ---------------------------------------------------------- evidence notes
// Ancient and traditional methods: what modern research says, verified
// beyond U.S. sources where it exists (FAO, WHO, Cochrane, the EU, journals),
// or a plain statement that there is none.
const S = (title, org, country, url, book) => ({ title, org, country, url, ...(book ? { book } : {}) });
const FAO_COMPOST = S('On-farm composting methods (Land and Water Discussion Paper 2, 2003)', 'Food and Agriculture Organization of the United Nations (FAO)', 'International', 'https://www.fao.org/4/y5104e/y5104e00.htm');
const ROTATION = [
  S('Crop rotational diversity enhances belowground communities and functions in an agroecosystem (Tiemann et al., Ecology Letters, 2015)', 'Peer-reviewed meta-analysis', 'United States', 'https://doi.org/10.1111/ele.12453'),
  S('The impact of crop rotation on soil microbial diversity: a meta-analysis (Venter, Jacobs and Hawkins, Pedobiologia, 2016)', 'Peer-reviewed meta-analysis', 'South Africa', 'https://doi.org/10.1016/j.pedobi.2016.04.001'),
];
const FERMENT = S('Fermented fruits and vegetables: a global perspective (Agricultural Services Bulletin 134, 1998)', 'Food and Agriculture Organization of the United Nations (FAO)', 'International', 'https://www.fao.org/3/x0560e/x0560e00.htm');
const POSTHARVEST = S('Prevention of post-harvest food losses: fruits, vegetables and root crops (Training Series 17/2, 1989)', 'Food and Agriculture Organization of the United Nations (FAO)', 'International', 'https://www.fao.org/4/t0073e/t0073e00.htm');
const SMOKE = S('WHO guidelines for indoor air quality: household fuel combustion (2014)', 'World Health Organization', 'International', 'https://www.who.int/publications/i/item/9789241548885');
const HERBAL = S('Herbal medicinal products: the Committee on Herbal Medicinal Products (HMPC) and its monographs', 'European Medicines Agency', 'European Union', 'https://www.ema.europa.eu/en/human-regulatory-overview/herbal-medicinal-products');
const BIRTH = [
  S('WHO recommendations on antenatal care for a positive pregnancy experience (2016)', 'World Health Organization', 'International', 'https://www.who.int/publications/i/item/9789241549912'),
  S('Managing complications in pregnancy and childbirth, 2nd edition (2017)', 'World Health Organization', 'International', 'https://www.who.int/publications/i/item/9789241565493'),
  S('Effect of timing of umbilical cord clamping of term infants on maternal and neonatal outcomes (McDonald et al., 2013)', 'Cochrane Database of Systematic Reviews', 'International', 'https://doi.org/10.1002/14651858.CD004074.pub3'),
  S('Continuous support for women during childbirth (Bohren et al., 2017)', 'Cochrane Database of Systematic Reviews', 'International', 'https://doi.org/10.1002/14651858.CD003766.pub6'),
];
const E = (verdict, text, sources) => ({ verdict, text, sources });
// Reader's notes (author, 2026-11-24): a book kept for what it teaches, whose worldview the
// household reads with care. Evolutionary worldviews are noted from the preconciliar Catholic
// teaching (Pius XII, Humani Generis, 1950). Political philosophy itself is left as it is.
const HUMANI_GENERIS = S('Humani Generis: concerning some false opinions threatening to undermine the foundations of Catholic doctrine (Pope Pius XII, 12 August 1950), paragraphs 5, 36 and 37', 'The Holy See', 'Vatican City', 'https://www.vatican.va/content/pius-xii/en/encyclicals/documents/hf_p-xii_enc_12081950_humani-generis.html', 'manual-cotter-humani-generis');
const QUOD_APOSTOLICI = S('Quod Apostolici Muneris: on socialism, communism and nihilism (Pope Leo XIII, 28 December 1878), in The Great Encyclical Letters of Pope Leo XIII', 'The Holy See', 'Vatican City', 'https://www.vatican.va/content/leo-xiii/en/encyclicals/documents/hf_l-xiii_enc_28121878_quod-apostolici-muneris.html', 'manual-leo-xiii-encyclicals');
const SUBSIDIARITY = S('Quadragesimo Anno (Pope Pius XI, 1931), paragraphs 79-80 (subsidiarity)', 'The Holy See', 'Vatican City', 'https://www.vatican.va/content/pius-xi/en/encyclicals/documents/hf_p-xi_enc_19310515_quadragesimo-anno.html');
const ANARCHISM = 'Kropotkin was also an anarchist: he wanted no state and no private ownership of productive property. The Church rejects both. Pope Leo XIII condemned the movements that would uproot lawful authority and property, and taught that authority comes from God. The book is kept for what it shows of solidarity and subsidiarity: neighbors, guilds and villages helping one another, and small bodies doing what they can do for themselves. Pope Pius XI taught that a higher body should help the lower ones, not absorb them, so the household reads Kropotkin as a witness to that order, not as an argument for abolishing the state.';
const NOTES = {
  'mutual-aid': {
    title: "A reader's note: evolution and anarchism, in the light of Catholic teaching",
    text: 'Kropotkin builds his case for cooperation on evolutionary theory, and reads human history as a chapter of nature\'s evolution. The book is kept for its history of mutual aid in villages, guilds and towns. Before the Second Vatican Council, Pope Pius XII warned against evolution offered as the explanation of all things, a monistic and pantheistic view of a world forever evolving, which he noted had not been fully proved even in the natural sciences (Humani Generis 5). He allowed inquiry into the origin of the human body from earlier living matter, its reasons weighed with moderation and not taken as certain, while the faith holds that "souls are immediately created by God" (36); and he excluded polygenism, since original sin comes from the one Adam (37). Read its history with profit, and its philosophy of nature with this in mind. ' + ANARCHISM,
    sources: [HUMANI_GENERIS, QUOD_APOSTOLICI, SUBSIDIARITY],
  },
  'fields-factories': {
    title: "A reader's note: for solidarity and subsidiarity, not anarchism",
    text: 'This book is kept for its practical case for small farms, local workshops and work done close to home, which agrees with the distributist and Catholic teaching that property and work should be widely shared. ' + ANARCHISM,
    sources: [QUOD_APOSTOLICI, SUBSIDIARITY],
  },
  // Culpeper's herbal: the plants for healing, not the astrology (author, 2026-11-25).
  'culpeper-herbal': {
    title: "A reader's note: the plants for healing, not the stars for fortune",
    text: 'Culpeper ties each herb to a planet and times its gathering by the stars. Keep the plant descriptions and medicinal uses (checked against the herb pages and their safety warnings); leave the astrology. St Thomas grants that the heavenly bodies can act on earthly bodies, as the sun and moon plainly do, but not directly on the mind or will; so to read a person\'s future or govern his choices by the stars is the superstition of divination, which the Church forbids.',
    sources: [
      S('Summa Theologiae I, q. 115, a. 3-4 (St Thomas Aquinas): whether the heavenly bodies cause what happens in bodies here below, and human acts', 'New Advent (Dominican Fathers translation, 1920)', 'International', 'https://www.newadvent.org/summa/1115.htm', 'manual-summa-17611'),
      S('Summa Theologiae II-II, q. 95, a. 5 (St Thomas Aquinas): whether divination by the stars is unlawful', 'New Advent (Dominican Fathers translation, 1920)', 'International', 'https://www.newadvent.org/summa/3095.htm', 'manual-summa-18755'),
    ],
  },
  // The rite of exorcism belongs to the priest (author, 2026-11-25: deliverance books must be Catholic).
  'rituale-romanum-1903': {
    title: "For priests only: the rite of exorcism",
    text: 'The Rituale gives the rite of exorcism to "the priest, or any other lawful minister of the Church" (Title X, chapter 1, rule 1), and warns him first not to believe readily that anyone is possessed (rule 3). The household does not use that rite. What the faithful may use is here too and in the books beside it: holy water, blessed salt and candles, the sign of the cross, the blessings of a home, and the Church\'s approved prayers, such as those to St Michael in the Raccolta. In any trouble of this kind, go first to your parish priest.',
    sources: [S('Rituale Romanum (Pustet, 1903), Title X, chapter 1, "De exorcizandis obsessis a daemonio", rules 1 and 3', 'The Holy See', 'Vatican City', IA('ritualeromanum00cath', 'ritualeromanum00cath.pdf'))],
  },
  // The eight principles: how each book sits with the faith (author, 2026-11-25).
  'ashby-introduction-cybernetics': {
    title: "A reader's note: a method, not a view of man",
    text: 'Ashby treats living things as machines that regulate themselves, because that is what his method can measure. Read him for the method: feedback, stability, and the rule that only variety can control variety. Do not read him as an account of what a person is. The Church teaches that the human soul is not a body or a mechanism but the spiritual form of the body, made directly by God.',
    sources: [S('Summa Theologiae I, q. 75, a. 1-2, and q. 76, a. 1 (St Thomas Aquinas)', 'New Advent (Dominican Fathers translation, 1920)', 'International', 'https://www.newadvent.org/summa/1075.htm')],
  },
  'seneca-moral-essays-1': {
    title: "A reader's note: a pagan the Fathers esteemed",
    text: 'Seneca was a pagan Stoic, but the Fathers held him in high regard: Tertullian calls him "often our own," and St Jerome lists him among the Church\'s writers. His teaching that hardship trains the good man stands close to the faith. Where he speaks of fate, an iron chain of causes that even the gods obey, the faith speaks of Providence: a loving Father who orders all things to their good. St Thomas keeps what is true in "fate" only as the order of second causes under God\'s Providence.',
    sources: [
      S('Tertullian, A Treatise on the Soul (De Anima), chapter 20', 'New Advent (Ante-Nicene Fathers)', 'International', 'https://www.newadvent.org/fathers/0310.htm'),
      S('St Jerome, Lives of Illustrious Men (De Viris Illustribus), chapter 12', 'New Advent (Nicene and Post-Nicene Fathers)', 'International', 'https://www.newadvent.org/fathers/2708.htm'),
      S('Summa Theologiae I, q. 22 (Providence) and q. 116 (Fate) (St Thomas Aquinas)', 'New Advent (Dominican Fathers translation, 1920)', 'International', 'https://www.newadvent.org/summa/1116.htm'),
    ],
  },
  'mcnabb-church-and-land': {
    title: "A reader's note: a Dominican and a distributist",
    text: 'Father Vincent McNabb, O.P., was a friend of Chesterton and Belloc and wrote as a priest of the Church. This book stands squarely within Catholic social teaching: the family as the first society, property widely held, and the land as the family\'s surest support.',
    sources: [S('Rerum Novarum (Pope Leo XIII, 1891), paragraphs 12-14 and 46', 'The Holy See', 'Vatican City', 'https://www.vatican.va/content/leo-xiii/en/encyclicals/documents/hf_l-xiii_enc_15051891_rerum-novarum.html')],
  },
  'ryan-distributive-justice': {
    title: "A reader's note: a priest who leaned on the state",
    text: 'Monsignor John A. Ryan was a Catholic priest and taught from Rerum Novarum. He also looked to laws and government more readily than the distributists did, and later in life he supported the New Deal so warmly that he was called "the Right Reverend New Dealer." Read him for his account of what is owed to each party. Weigh his remedies against the principle of subsidiarity: what families and local bodies can do, the state should not take from them.',
    sources: [S('Quadragesimo Anno (Pope Pius XI, 1931), paragraphs 79-80 (subsidiarity)', 'The Holy See', 'Vatican City', 'https://www.vatican.va/content/pius-xi/en/encyclicals/documents/hf_p-xi_enc_19310515_quadragesimo-anno.html')],
  },
  'clements-plant-succession': {
    title: "A reader's note: plants, read with Catholic teaching on evolution",
    text: 'Clements studies how vegetation recovers and changes on the ground, which is what the household needs from him. In places he speaks of the "evolution" of vegetation and climate over the ages. Read those passages as Kropotkin is read: Pope Pius XII allowed research into the development of living bodies, but warned against evolution offered as the explanation of all things.',
    sources: [HUMANI_GENERIS],
  },
  'cooley-social-organization': {
    title: "A reader's note: a secular sociologist",
    text: 'Cooley wrote as a secular sociologist of the Progressive Era, and he looked for a great deal from democracy and public opinion. His "primary groups" (the family, the neighbors, the play-group) agree with the Church\'s teaching that the family is older than the state and comes before it. His hopes for a "larger mind" in society are his own.',
    sources: [S('Rerum Novarum (Pope Leo XIII, 1891), paragraphs 12-14', 'The Holy See', 'Vatican City', 'https://www.vatican.va/content/leo-xiii/en/encyclicals/documents/hf_l-xiii_enc_15051891_rerum-novarum.html')],
  },
  'moreno-who-shall-survive': {
    title: "A reader's note: maps of ties, and a mistaken hope in eugenics",
    text: 'Moreno\'s sociograms, maps of who chooses whom, are why this book is here. He mocks the "eugenic dreamer," yet in his closing chapters he still imagines sorting people into "eugenic groups" and hopes only that sterilization will be "discarded or undergo modification." The Church condemned eugenic sterilization and any claim of the state to decide who may marry and have children. Read him for the maps, not for that.',
    sources: [S('Casti Connubii (Pope Pius XI, 31 December 1930), paragraphs 68-71', 'The Holy See', 'Vatican City', 'https://www.vatican.va/content/pius-xi/en/encyclicals/documents/hf_p-xi_enc_19301231_casti-connubii.html', 'manual-casti-connubii-1930')],
  },
  'poincare-science-method': {
    title: "A reader's note: the science, not the philosophy",
    text: 'Poincaré was a great mathematician, not a man of faith, and he held that some scientific laws are partly conventions we choose for convenience. The book is here for its chapters on chance: how small causes can have great effects that no one can foresee. That is a lesson in humility before what we cannot predict, which fits the faith well.',
    sources: [],
  },
  'cournot-theory-of-wealth': {
    title: "A reader's note: a model, not a morality",
    text: 'Cournot shows how two sellers settle on prices when each answers the other. It describes how people do act when each seeks his own gain. It does not say how they ought to act: for that, the household follows the just price and charity toward a neighbor in need (About › Principles, Game Theory).',
    sources: [S('Summa Theologiae II-II, q. 77, a. 1 (St Thomas Aquinas): cheating in buying and selling', 'New Advent (Dominican Fathers translation, 1920)', 'International', 'https://www.newadvent.org/summa/3077.htm')],
  },
  'nordstrom-game-theory': {
    title: "A reader's note: rational, but not only for oneself",
    text: "Nordstrom's games begin from two assumptions: each player wants the largest payoff for himself, and each reasons perfectly. In one class game she asks players to set aside feelings of morality and guilt and to reason alone. Read the book for its method, which is clear and easy to play with children at the table: cutting a cake fairly, the prisoner's dilemma, the volunteer's dilemma (someone must call the power company, and each hopes another will), and dealings that repeat. Do not read its assumptions as an account of how a person ought to act. Justice is the steady will to give each one what is his, and Pope Pius XI taught that free competition, useful within limits, cannot rule economic life: justice and charity must. The household plays to see clearly, then keeps faith with its neighbors because that is just, and its chapters on repeated play show why that is also wise.",
    sources: [S("Summa Theologiae II-II, q. 58, a. 1 (St Thomas Aquinas): whether justice is the perpetual and constant will to render to each one his right", "New Advent (Dominican Fathers translation, 1920)", "International", "https://www.newadvent.org/summa/3058.htm"), S("Quadragesimo Anno (Pope Pius XI, 15 May 1931), paragraph 88: free competition cannot direct economic life", "The Holy See", "Vatican City", "https://www.vatican.va/content/pius-xi/en/encyclicals/documents/hf_p-xi_enc_19310515_quadragesimo-anno.html")],
  },
};

// Cross-listing (author, 2026-11-25): a book sits on ONE shelf, but may ALSO be listed in another
// section, shown there as "shelved in ...". Never a second copy. "Branch|Subject|Section": [keys].
const ALSO = {
  // The Western canon, ancient to medieval, in rough order of writing. Homer, Virgil, Dante,
  // Aesop and Plutarch already sit on the Literature shelf itself.
  'The Arts of Learning|Literature and poetry|The Western canon, ancient to medieval (shelved elsewhere)': [
    'douay-rheims', 'plato-republic', 'aristotle-organon-1', 'aristotle-organon-2', 'hicks-aristotle-de-anima', 'aristotle-ethics', 'aristotle-politics',
    'aristotle-rhetoric', 'aristoxenus-harmonics', 'euclid-elements-1', 'euclid-elements-2', 'euclid-elements-3', 'cicero-on-oratory', 'vitruvius',
    'seneca-moral-essays-1', 'quintilian-institutes-1', 'quintilian-institutes-2', 'epictetus-discourses', 'nicomachus-arithmetic', 'marcus-meditations',
    'augustine-confessions', 'augustine-city-of-god-1', 'augustine-city-of-god-2', 'boethius-consolation',
    'aquinas-of-god-and-his-creatures', 'summa-17611', 'summa-17897', 'summa-18755', 'summa-19950', 'imitation-of-christ',
  ],
  // Moral theology serves Ethics too (author asked for Prümmer under Ethics).
  'Practical Knowledge|Ethics|Moral theology (shelved in Sacred Theology)': ['riley-epikeia', 'prummer-vademecum-1921', 'prummer-manuale-1', 'prummer-manuale-2', 'prummer-manuale-3', 'slater-moral-theology', ...Array.from({ length: 5 }, (_, i) => `koch-preuss-moral-theology-${i + 1}`)],
};

const RETRIEVAL = [
  S('Test-enhanced learning: taking memory tests improves long-term retention (Roediger and Karpicke, Psychological Science, 2006)', 'Peer-reviewed study', 'United States', 'https://doi.org/10.1111/j.1467-9280.2006.01693.x'),
  S('Distributed practice in verbal recall tasks: a review and quantitative synthesis (Cepeda et al., Psychological Bulletin, 2006)', 'Peer-reviewed meta-analysis', 'United States and United Kingdom', 'https://doi.org/10.1037/0033-2909.132.3.354'),
  S('Improving students\' learning with effective learning techniques (Dunlosky et al., Psychological Science in the Public Interest, 2013)', 'Peer-reviewed review', 'United States', 'https://doi.org/10.1177/1529100612453266'),
];
const EVIDENCE = {
  'mason-home-education': E('supported', 'Narration, telling back from memory what was just read, is retrieval practice, and her short lessons spread over days are spaced practice: the two study methods a major review of learning techniques rates most useful. Recalling material beats rereading it for long-term memory.', RETRIEVAL),
  'montessori-method': E('mixed', 'A Campbell systematic review found Montessori education had positive effects on academic and non-academic outcomes, and a longitudinal study of preschoolers admitted by lottery found gains over three years. Studies vary in quality, and "Montessori" schools vary in how faithfully they follow the method.', [
    S('Montessori education\'s impact on academic and nonacademic outcomes: a systematic review (Randolph et al., 2023)', 'Campbell Systematic Reviews', 'International', 'https://doi.org/10.1002/cl2.1330'),
    S('Montessori preschool elevates and equalizes child outcomes: a longitudinal study (Lillard et al., Frontiers in Psychology, 2017)', 'Peer-reviewed study', 'United States', 'https://doi.org/10.3389/fpsyg.2017.01783'),
  ]),
  'king-soil': E('supported', 'Composting and manuring, as taught here, raise soil organic matter and feed soil life; FAO sets out the same methods for small farms today. Rotating crops raises soil microbial diversity and soil carbon in meta-analyses from two continents.', [FAO_COMPOST, ...ROTATION]),
  'hopkins-soil-fertility': E('supported', 'Rotation with legumes and returning manure to the land are confirmed: meta-analyses find crop rotation raises soil microbial diversity and soil carbon. FAO teaches composting for the same end.', [...ROTATION, FAO_COMPOST]),
  'farmers-forty-centuries': E('supported', 'The East Asian practice King saw, returning every residue to the soil and rotating crops, is supported by modern composting guidance and by meta-analyses of crop rotation.', [FAO_COMPOST, ...ROTATION]),
  'tracy-saving-seeds': E('supported', 'The old rule (dry the seed well, then keep it cool and dry) is the basis of the international genebank standards, which dry seed to low moisture and store it cold to lengthen its life.', [
    S('Genebank Standards for Plant Genetic Resources for Food and Agriculture (2014)', 'Food and Agriculture Organization of the United Nations (FAO)', 'International', 'https://www.fao.org/agriculture/crops/thematic-sitemap/theme/seeds-pgr/gbs/en/'),
  ]),
  'bailey-nursery-book': E('supported', 'Grafting is established practice worldwide; a review in Scientia Horticulturae describes grafted vegetables used across Asia and Europe for disease resistance and vigor.', [
    S('Current status of vegetable grafting: diffusion, grafting techniques, automation (Lee et al., Scientia Horticulturae, 2010)', 'Peer-reviewed review', 'International (Korea, Japan, United States)', 'https://doi.org/10.1016/j.scienta.2010.08.003'),
  ]),
  'cheyney-farm-woodlot': E('supported', 'Coppice, cutting broadleaf trees to the stump and letting them regrow, is documented by the EU research network EuroCoppice (35 countries) as a traditional land use still managed for firewood, poles and wildlife across Europe.', [
    S('Coppice Forests in Europe (Unrau et al., eds., 2018), final volume of COST Action FP1301 EuroCoppice', 'University of Freiburg and the European Cooperation in Science and Technology (COST)', 'European Union', 'https://www.eurocoppice.uni-freiburg.de/coppice-forests-in-europe'),
  ]),
  'klar-wood-distillation': E('mixed', 'Charcoal worked into soil (biochar) raised crop yields by about 10% on average in a meta-analysis, with wide variation by soil; the gains were largest on acid, poor soils. Burning charcoal makes carbon monoxide: never in a closed room or tent.', [
    S('A quantitative review of the effects of biochar application to soils on crop productivity using meta-analysis (Jeffery et al., Agriculture, Ecosystems and Environment, 2011)', 'Peer-reviewed meta-analysis', 'United Kingdom and the Netherlands', 'https://doi.org/10.1016/j.agee.2011.08.015'),
  ]),
  'gillmore-limes-mortars': E('supported', 'Lime mortar is still used to repair old masonry. Laboratory testing has measured how the kind of lime, the sand and the curing time set its strength, the basis for choosing a repair mix.', [
    S('Masonry repair lime-based mortars: factors affecting the mechanical behavior (Lanas and Alvarez, Cement and Concrete Research, 2003)', 'Peer-reviewed study', 'Spain', 'https://doi.org/10.1016/S0008-8846(03)00210-2'),
  ]),
  'nightingale-notes-nursing': E('supported', 'Her fresh air and clean hands are now WHO guidance: WHO recommends natural ventilation to cut airborne infection where the sick are cared for, and hand hygiene as the first defense against spreading infection.', [
    S('Natural ventilation for infection control in health-care settings (2009)', 'World Health Organization', 'International', 'https://www.who.int/publications/i/item/9789241547857'),
    S('WHO guidelines on hand hygiene in health care (2009)', 'World Health Organization', 'International', 'https://www.who.int/publications/i/item/9789241597906'),
  ]),
  'jardine-midwifery': E('mixed', 'Partly out of date (1899). Clean hands and a clean birth still hold, but much else has changed: where this book differs from WHO guidance, follow WHO. Cochrane reviews support waiting at least a minute before clamping a healthy term baby\'s cord, and continuous support from a companion through labor.', BIRTH),
  'prenatal-care-1914': E('mixed', 'Partly out of date (1914). Its rest, food and warning signs largely hold; WHO\'s 2016 antenatal recommendations are the current standard, with more visits and tests than this book knew.', BIRTH.slice(0, 2)),
  'culpeper-herbal': E('none', 'Mostly untested. Few of these remedies have been tried in modern trials, and some plants named are poisonous. The EU\'s herbal committee publishes monographs on the herbs that do have evidence of use; the Herbs pages show Tier 1 evidence and safety notes. Read this as history, never as a dosing guide.', [HERBAL]),
  'millspaugh-medicinal-plants': E('none', 'Its botany and drawings are reliable; its 19th-century medical uses are mostly untested, and several plants are poisonous. Check any herb against the EU monographs and the Herbs pages before use.', [HERBAL]),
  'fb-1939-storage': E('supported', 'FAO\'s post-harvest manual teaches the same principles: cool, humid, dark and ventilated storage slows the spoiling of roots and fruit.', [POSTHARVEST]),
  'corbett-ice-houses': E('supported', 'Keeping produce cold slows spoilage, the principle behind every ice house and root cellar; FAO\'s post-harvest manual sets out cool storage for fruit and roots.', [POSTHARVEST]),
  'tomlinson-common-salt': E('supported', 'Salt draws water out of meat and fish, which stops most spoilage bacteria; FAO\'s manual for small meat processors sets out salting and curing. Old recipes may call for saltpeter: follow modern limits on nitrite.', [
    S('Meat processing technology for small to medium scale producers (Heinz and Hautzinger, RAP Publication 2007/20)', 'Food and Agriculture Organization of the United Nations (FAO)', 'International', 'https://agris.fao.org/search/en/records/6472497e08fd68d54600a7e6'),
  ]),
  'booth-art-brewing': E('supported', 'Fermentation preserves: the acid and alcohol it makes hold back spoilage, as FAO\'s global review explains. Clean equipment still matters, and alcohol carries its own health risks.', [FERMENT]),
  'alwood-cider-making': E('supported', 'Fermenting fruit preserves it, as FAO\'s global review explains; cider that sours too far becomes vinegar, itself a preservative. Clean equipment matters.', [FERMENT]),
  'fb-1424-vinegar': E('supported', 'Vinegar\'s acid preserves food: FAO\'s review of fermented fruits and vegetables explains how. Use tested recipes for pickling strength.', [FERMENT]),
  'fb-1889-fireplaces': E('supported', 'With a warning: WHO\'s guidelines on household fuel find that smoke from open fires and poorly vented stoves harms the lungs and heart. Vent every stove and fireplace outdoors and keep a carbon monoxide alarm.', [SMOKE]),
  'senner-heating-farm-home': E('supported', 'Venting and drawing a stove well is confirmed by WHO\'s guidelines on household fuel, which find indoor smoke harms the lungs and heart. Keep a carbon monoxide alarm.', [SMOKE]),
  'mairet-vegetable-dyes': E('none', 'No health research applies here: plant dyes work, and colorfastness depends on the mordant. Alum is the gentlest; old recipes also use chrome, copper and tin salts, which are toxic. Wear gloves and keep them away from children and drains.', []),
};

// Taken out by the author's decision: evolutionary theory is not part of this library (2026-11-24).
// John Dewey removed at the author's decision (2026-11-24): his naturalist philosophy of education is at odds with
// the Catholic teaching on education this shelf follows (Pius XI, Divini Illius Magistri).
// Sertillanges in French removed by the author (2026-11-25); the English is still under copyright.
const REMOVED = ['darwin-vegetable-mould', 'dewey-how-we-think', 'sertillanges-vie-intellectuelle', 'chambers-book-of-days-1', 'chambers-book-of-days-2'];

// ----------------------------------------------------------------- rebuild
const byKey = new Map(manifest.guides.map((g) => [g.key.replace(/^manual-/, ''), g]));
for (const k of REMOVED) byKey.delete(k);
const problems = [];
for (const [key, file, id, pdf, title, summary, year, fams, extra] of NEW) {
  for (const f of fams) if (!families.has(f)) problems.push(`${key}: unknown family "${f}"`);
  byKey.set(key, {
    key: `manual-${key}`,
    kind: 'manual',
    title,
    summary,
    source: extra?.source ?? 'Internet Archive scan',
    source_url: extra?.url ?? IA(id, pdf),
    ...(extra?.commercial_ok === false ? { commercial_ok: false } : {}),
    ...(extra?.local ? { local_source: extra.local } : {}),
    ...(extra?.html_text ? { html_text: extra.html_text } : {}),
    ...(extra?.household_until ? { household_until: extra.household_until } : {}),
    ...(extra?.encoding ? { encoding: extra.encoding } : {}),
    ...(extra?.skill ? { skill: extra.skill } : {}),
    license: extra?.license ?? (year === 'gov' ? 'Public domain (U.S. government work)' : `Public domain in the U.S. (published ${year}, before 1931)`),
    file,
    topic: null,
    families: fams,
    needs: [],
  });
}

const placed = new Map();
const out = [];
const branches = BRANCHES.map((b) => ({
  name: b.name,
  numeral: b.numeral,
  definition: b.definition,
  basis: b.basis,
  subjects: b.subjects.map(([name, about, items]) => {
    const sections = Array.isArray(items) ? [['', items]] : Object.entries(items);
    for (const [sec, keys] of sections) {
      for (const k of keys) {
        const g = byKey.get(k);
        if (!g) { problems.push(`no book "${k}" (${b.name} › ${name})`); continue; }
        if (placed.has(k)) { problems.push(`"${k}" is on two shelves: ${placed.get(k)} and ${name}`); continue; }
        const topic = [b.name, name, sec].filter(Boolean).join(' › ');
        placed.set(k, topic);
        g.topic = topic;
        if (EVIDENCE[k]) g.evidence = EVIDENCE[k];
        else delete g.evidence;
        if (NOTES[k]) g.reader_note = NOTES[k];
        else delete g.reader_note;
        out.push(g);
      }
    }
    return { name, about, sections: sections.map(([s]) => s).filter(Boolean) };
  }),
}));
for (const [where, keys] of Object.entries(ALSO)) {
  const [bn, sn, sec] = where.split('|');
  const su = branches.find((b) => b.name === bn)?.subjects.find((x) => x.name === sn);
  if (!su) { problems.push(`cross-list: no subject "${bn} › ${sn}"`); continue; }
  su.also = [];
  for (const k of keys) {
    if (!placed.has(k)) problems.push(`cross-list "${sec}": no book "${k}"`);
    else if (placed.get(k).startsWith(`${bn} › ${sn}`)) problems.push(`cross-list "${sec}": "${k}" already sits on that shelf`);
    else if (su.also.some((a) => a.key === k)) problems.push(`cross-list "${sec}": "${k}" twice`);
    else su.also.push({ section: sec, key: `manual-${k}` });
  }
  if (!su.sections.includes(sec)) su.sections.push(sec);
}
for (const k of byKey.keys()) if (!placed.has(k)) problems.push(`"${k}" is on no shelf`);
// Works on the Index stay out (author, 2026-11-25). Erasmus: the Colloquies, the Praise of Folly
// (Moria), the Tongue (Lingua), the Institution of Christian Marriage, and the letter on eating meat,
// condemned before 1600 and still condemned under the 1900 Index (General Decree 1).
const PROHIBITED = [/colloqu/i, /praise of folly|moriae encomium|\bmoria\b/i, /\blingua\b/i, /christian(i)? matrimoni|institution of christian marriage/i, /esu carnium|eating (of )?meat/i];
for (const g of byKey.values()) {
  if (/erasm/i.test(`${g.title} ${g.source ?? ''} ${g.key}`) && PROHIBITED.some((re) => re.test(`${g.title} ${g.summary ?? ''} ${g.key}`)))
    problems.push(`"${g.title}" is a work of Erasmus on the Index and may not be shelved`);
}
for (const k of Object.keys(NOTES)) if (!placed.has(k)) problems.push(`note for unknown book "${k}"`);
for (const src of [...Object.values(NOTES), ...Object.values(EVIDENCE)].flatMap((n) => n.sources ?? [])) if (src.book && !placed.has(src.book.replace(/^manual-/, ''))) problems.push(`source "${src.title}" names no Library book "${src.book}"`);
for (const k of Object.keys(EVIDENCE)) if (!placed.has(k)) problems.push(`evidence for unknown book "${k}"`);
if (problems.length) {
  console.error(problems.join('\n'));
  process.exit(1);
}

delete manifest.topics;
manifest.about =
  'Manuals bundled with the app (spec: Reference library). Each file is downloaded by `npm run fetch:manuals`, checked against the sha256 recorded the first time (manifest.lock.json), and shipped with the installer; the PDFs are not committed to git. Sources are U.S. government works or books published before 1931 (public domain in the U.S.). Military manuals are kept only when a public-release statement was confirmed or none is restricted. branches = the order of knowledge (scripts/library-order.mjs writes it): Branch › Subject › Section. topic = the one shelf a book sits on, by its end; families = skill families it also serves (data/reference/skills.json); evidence = what modern research says of an old method; reader_note = how to read a book\'s worldview; commercial_ok = false marks an item a sold edition must leave out.';
// The Library's own guides and cards (data/reference/guides.json) sit on the same shelves.
const GUIDE_SHELF = {
  'water-make-safe': 'Productive Knowledge › Armament: building, tools and machines › Water works: wells, supply, purification and plumbing',
  'water-boil-bleach-card': 'Productive Knowledge › Armament: building, tools and machines › Water works: wells, supply, purification and plumbing',
  'water-store': 'Productive Knowledge › Armament: building, tools and machines › Water works: wells, supply, purification and plumbing',
  'water-crude-means': 'Productive Knowledge › Armament: building, tools and machines › Water works: wells, supply, purification and plumbing',
  'co-safety': 'Practical Knowledge › Economics: running the household › Preparedness',
  'co-card': 'Practical Knowledge › Economics: running the household › Preparedness',
  'power-outage-food-card': 'Practical Knowledge › Economics: running the household › Preparedness',
  'basic-kit': 'Practical Knowledge › Economics: running the household › Preparedness',
  'mushroom-checklist-card': 'Productive Knowledge › Hunting and the table › Hunting, trapping, fishing and foraging',
  'carrot-family-card': 'Productive Knowledge › Hunting and the table › Hunting, trapping, fishing and foraging',
  'agorism-outline': 'Practical Knowledge › Politics: the common life › Political economy',
  'aquaponics-basics': 'Productive Knowledge › Hunting and the table › Hunting, trapping, fishing and foraging',
  'off-grid-power-basics': 'Productive Knowledge › Armament: building, tools and machines › Electricity and radio',
  'de-modo-studendi': 'The Arts of Learning › Study, teaching and thinking › How to study',
  'resolving-a-quarrel': 'Practical Knowledge › Economics: running the household › Relationships and communication',
  // Pioneer skills, the Depression years, and life without a home (author, 2026-11-30).
  'lye-soap-from-ash': 'Productive Knowledge › Armament: building, tools and machines › Workshop crafts',
  'vinegar-from-scraps-card': 'Productive Knowledge › Hunting and the table › Brewing and cider',
  'tallow-candles-card': 'Productive Knowledge › Armament: building, tools and machines › Workshop crafts',
  'charcoal-sand-filter': 'Productive Knowledge › Armament: building, tools and machines › Water works: wells, supply, purification and plumbing',
  'whitewash-card': 'Productive Knowledge › Armament: building, tools and machines › Masonry, lime, brick and earth',
  'hardtack-card': 'Productive Knowledge › Hunting and the table › Cooking and baking',
  'pemmican': 'Productive Knowledge › Hunting and the table › Preserving and storing',
  'clay-bank-oven': 'Productive Knowledge › Hunting and the table › Cooking and baking',
  'spring-box': 'Productive Knowledge › Armament: building, tools and machines › Water works: wells, supply, purification and plumbing',
  'flax-to-linen': 'Productive Knowledge › Fabric-making › Spinning, weaving and dyeing',
  'wood-ash-garden-card': 'Productive Knowledge › Agriculture › Soil and compost',
  'pioneer-homestead-system': 'Practical Knowledge › Economics: running the household › Preparedness',
  'depression-thrift': 'Practical Knowledge › Economics: running the household › Accounts',
  'without-a-home-first-days': 'Practical Knowledge › Economics: running the household › Without a home',
  'without-a-home-cold-card': 'Practical Knowledge › Economics: running the household › Without a home',
  'without-a-home-heat-card': 'Practical Knowledge › Economics: running the household › Without a home',
  'without-a-home-feet-card': 'Practical Knowledge › Economics: running the household › Without a home',
};
const guidesPath = join(root, 'data', 'reference', 'guides.json');
const guideFile = JSON.parse(readFileSync(guidesPath, 'utf8'));
const shelfOk = (t) => {
  const [b, sub, sec] = t.split(' › ');
  const br = branches.find((x) => x.name === b);
  const su = br?.subjects.find((x) => x.name === sub);
  return !!su && (sec ? su.sections.includes(sec) : su.sections.length === 0);
};
for (const g of guideFile.guides) {
  const t = GUIDE_SHELF[g.key];
  if (!t) problems.push(`guide "${g.key}" is on no shelf`);
  else if (!shelfOk(t)) problems.push(`guide "${g.key}": no such shelf "${t}"`);
  else g.topic = t;
}
if (problems.length) {
  console.error(problems.join('\n'));
  process.exit(1);
}
writeFileSync(guidesPath, JSON.stringify(guideFile, null, 2) + '\n');

const ordered = { about: manifest.about, branches, guides: out };
writeFileSync(path, JSON.stringify(ordered, null, 2) + '\n');
console.log(`${out.length} books on ${branches.reduce((a, b) => a + b.subjects.length, 0)} subjects in ${branches.length} branches; ${Object.keys(EVIDENCE).length} evidence notes; ${NEW.length} new.`);
