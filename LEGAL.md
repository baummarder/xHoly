# Legal and Compliance Policy

**Status:** project policy and source summary — **not legal advice**
**Last reviewed:** 2026-11-29

This document explains how xHoly approaches intellectual property, interoperability research, trademarks and rightsholder relations. It distinguishes three things that must not be confused:

1. **Verified legal sources** — statutory text and official publications.
2. **Project policy** — rules xHoly chooses to follow.
3. **Legal uncertainties** — questions that require case-specific assessment or qualified counsel.

Nothing in this repository constitutes a legal opinion, a licence from a third party, or evidence of approval by any company.

---

## 1. Legal foundation: Germany and the European Union

xHoly is developed in a German/EU context. The relevant copyright framework for computer programs is the German *Urheberrechtsgesetz* (UrhG) and Directive 2009/24/EC.

### 1.1 What the law protects

[§ 69a UrhG](https://www.gesetze-im-internet.de/urhg/__69a.html) protects computer programs in all forms of expression, but states explicitly:

> "Ideen und Grundsätze, die einem Element eines Computerprogramms zugrunde liegen, einschließlich der den Schnittstellen zugrundeliegenden Ideen und Grundsätze, sind nicht geschützt."

Ideas and principles underlying program elements — **including interface ideas and principles** — are not protected. This is the statutory basis often invoked for interoperability work. It protects *ideas*, not copied *expression*: artwork, music, text, characters and other game assets remain protected by ordinary copyright.

### 1.2 Observation and testing

[§ 69d(3) UrhG](https://www.gesetze-im-internet.de/urhg/__69d.html) allows a lawful user to:

> "das Funktionieren dieses Programms beobachten, untersuchen oder testen, um die … Ideen und Grundsätze zu ermitteln",

but only while performing acts of loading, displaying, running, transmitting or storing that the user is entitled to perform. This is observation/testing — **not** a general decompilation right.

### 1.3 Decompilation for interoperability — narrow and conditional

[§ 69e UrhG](https://www.gesetze-im-internet.de/urhg/__69e.html) permits reproduction of code or translation of code form only when:

> "unerläßlich … um die erforderlichen Informationen zur Herstellung der Interoperabilität eines unabhängig geschaffenen Computerprogramms mit anderen Programmen zu erhalten"

and three cumulative conditions are met: the act is performed by a licensee or authorised person; the information is not already readily available; and the act is confined to the parts necessary for interoperability.

§ 69e(2) then restricts the resulting information: it may not be used for other purposes, may not be passed to third parties except as necessary for that interoperability, and may not be used to develop a program with substantially similar expression. § 69e(3) applies the Berne-style three-step limitation: normal exploitation must not be impaired and legitimate interests must not be unreasonably prejudiced.

**This is not a blanket permission for unrestricted reverse engineering.** Whether any specific xHoly activity qualifies depends on facts xHoly cannot establishing here — lawful-user status, indispensability, availability of information, scope of copying and purpose. Those questions require qualified legal review.

### 1.4 EU Directive 2009/24/EC

[Directive 2009/24/EC, Articles 5–6 (EUR-Lex)](https://eur-lex.europa.eu/eli/dir/2009/24/oj/eng) contains the corresponding rules. Article 6(1) uses the same "indispensable … interoperability of an independently created computer program" test; Article 6(2)(c) excludes using the information for:

> "the development, production or marketing of a computer program substantially similar in its expression, or for any other act which infringing copyright."

Article 8 confirms that contractual provisions contrary to Article 6 or Article 5(2)/(3) are null and void, while expressly preserving other law, including trade marks, unfair competition, trade secrets and contract law.

**Source caveat:** the EUR-Lex page body was not directly retrievable during research; the quoted wording was obtained from the official EUR-Lex search index and cross-checked against the EUR-Lex PDF and legislation.gov.uk. The wording is consistent across all three. Treat this as verified text but re-check the official page before relying on it.

### 1.5 What this means for xHoly (project policy)

xHoly restricts itself to:

- independently written code;
- publicly documented interfaces and behaviour;
- no copying of proprietary source code, binaries, artwork, audio, text or game data;
- no circumvention of access controls;
- no distribution of game content or firmware.

xHoly does **not** claim that § 69e or Article 6 automatically authorises every research activity. It does not claim legal clearance. Contributors must make their own assessments and are responsible for the material they supply.

---

## 2. Microsoft and Xbox

- xHoly is independently developed. Microsoft is not the developer, maintainer or sponsor of xHoly.
- No endorsement, partnership or authorisation is claimed.
- "Microsoft", "Xbox", "Xbox One", "Xbox Series X|S" and related names are trademarks owned by Microsoft. See [TRADEMARKS.md](TRADEMARKS.md).
- The official [Microsoft Trademark and Brand Guidelines](https://www.microsoft.com/en-us/legal/intellectualproperty/trademarks) state that brand assets are "proprietary assets owned exclusively by Microsoft" and instruct users: "Don't imply an affiliation, endorsement, sponsorship, or approval with or by Microsoft." They also allow a truthful, non-confusing statement that a product is interoperable or compatible.
- Microsoft's official [GDK download notice](https://learn.microsoft.com/en-us/gaming/gdk/docs/gdk-dev/development-downloads/development-downloads-gdk?view=gdk-2610) states that use of downloaded files "is subject to the terms and conditions of the Xbox Game Development Kit Agreement" and that without a valid GDK Agreement a party is "not authorized to use these files". Microsoft's [resource access page](https://learn.microsoft.com/en-us/gaming/gdk/docs/gdk-dev/development-downloads/access-resources) similarly requires onboarding as an Xbox development partner with a valid GDK Agreement. xHoly therefore contains no GDK files and makes no claim to GDK entitlement.
- Microsoft's [Services Agreement](https://www.microsoft.com/en-us/servicesagreement) prohibits reverse engineering and emulation of services/consoles "except and only to the extent that the applicable copyright law expressly permits doing so". xHoly does not assert that this clause is void; it simply does not use Microsoft services or consoles as part of its development.
- Microsoft's own backward-compatibility support page notes that those titles "use an emulator for the older XBOX operating systems". That describes Microsoft's first-party emulator and is **not** a policy authorising third-party emulators.
- No official Microsoft source approving xHoly was found. Absence of evidence is not proof of absence, but no approval is claimed.

---

## 3. Rockstar Games and Take-Two Interactive

Rockstar Games and Take-Two Interactive are independent rightsholders. xHoly is not affiliated with either. Their trademarks and copyrighted works remain their property.

Official terms ([Rockstar Legal](https://www.rockstargames.com/legal), [Take-Two Terms of Service](https://www.take2games.com/legal/en-US/)) provide that game content is **licensed, not sold**, for personal non-commercial use, and that all rights in code, artwork, characters, names, dialogue and other material are reserved. Both terms restrict reverse engineering **with an explicit statutory carve-out** for exceptions deriving from EU Directive 2009/24 or other applicable law.

Take-Two's terms additionally prohibit "any unauthorized server that modifies, emulates, or otherwise connects to any of the Services" and restrict use of the Services through remote servers or virtual PCs without written terms. Rockstar's [Mod Guidelines](https://www.rockstargames.com/community-resources/mod-guidelines) state plainly: "These Mod Guidelines Are Not a License" and "Rockstar Games does not endorse or sponsor any third-party project or mod."

**Project policy:** xHoly distributes no Rockstar or Take-Two game files, assets, source code, tools or firmware. Compatibility research does not imply authorisation to distribute game content. No specific emulator policy issued by either company was found, and this document does not invent one. No company has been contacted about xHoly in this milestone and no permission or partnership is claimed.

*Source caveat:* the Rockstar Legal page body was JavaScript-rendered and not directly fetchable; its text was obtained from the official search index and cross-checked on regional versions of the same official URL. Take-Two terms were fetched directly. Historical product manuals and SEC-filed publisher agreements contain additional restrictions, but they are product-specific or B2B contracts and must not be generalised into an end-user policy.

---

## 4. Other rightsholders

The same principles apply to hardware manufacturers, other game publishers, software licensors, middleware providers and third-party SDK providers. xHoly does not include their proprietary material and makes no claim about their policies beyond officially published text. Anyone contributing material involving a third party must identify the source and its licence.

---

## 5. Open-source licensing

The project is licensed under **Apache License 2.0** (`Cargo.toml`, [LICENSE](LICENSE)). Dependencies and bundled assets are documented in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md). Crate metadata is used as the license source and has not been separately legal-reviewed; ambiguities are flagged rather than silently resolved.

---

## 6. Distribution policy

xHoly does **not** distribute:

- commercial game ROMs, discs or dumps;
- proprietary firmware or console keys;
- Microsoft GDK/SDK files or NDA material;
- proprietary source code from any rightsholder;
- unauthorised game assets, textures, audio or artwork;
- instructions for bypassing access controls or acquiring unauthorised material.

Users are responsible for ensuring they have the rights required for any material they independently supply or use.

---

## 7. Rightsholder relations

xHoly may in future seek clarification, permission or cooperation from relevant rightsholders. As of this document, **no contact, permission, licence, sponsorship or partnership is claimed**. If verified public contact channels are collected, they are recorded in [RIGHTSHOLDER_CONTACTS.md](docs/legal/RIGHTSHOLDER_CONTACTS.md). No company was contacted as part of M50.

---

## 8. Disclaimer

xHoly is an independent research project. It is not affiliated with, endorsed by, sponsored by or approved by Microsoft, Xbox, Rockstar Games or Take-Two Interactive. All third-party trademarks belong to their respective owners. This documentation is informational and is **not legal advice**. Users must comply with applicable law and licences. Legal questions marked uncertain here require case-specific review by qualified counsel.
