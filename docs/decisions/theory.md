# Theory

What a pin reads, and why. Silcrow's laws apply this theory; the rules it does not decide are named as operational constraints at the end. Measures come from the history of Silcrow's own repository, a monorepo of six projects and two single-project repositories, judged by agent readers who did not know the rule under test; on the held-out sample one judge made both passes, so their agreement overstates independence.

## The object

A law states a behaviour. Its decision set is the code whose change can change that behaviour. A pin reads a set of code. A miss is code of the decision set no pin of the law reads: a behaviour change passes silently. Noise is code a pin reads outside the decision set: a drift that asks for a re-read for nothing (Arnold and Bohner 1993, [doi:10.1109/ICSM.1993.366933](https://doi.org/10.1109/ICSM.1993.366933)).

## Six premises

P1. A decision is a record with an identity. A decision with no record of its own evaporates (Jansen and Bosch 2005, [doi:10.1109/WICSA.2005.61](https://doi.org/10.1109/WICSA.2005.61)), and a record not tied to code goes stale without a signal (Cleland-Huang et al. 2003, [doi:10.1109/TSE.2003.1232285](https://doi.org/10.1109/TSE.2003.1232285)). A law is a short record with a stable id, retired in place.

P2. The decision set can only be approximated. Minimal slices are uncomputable (Weiser 1984, [doi:10.1109/TSE.1984.5010248](https://doi.org/10.1109/TSE.1984.5010248)), so every tool chooses its error. Silcrow over-approximates and names what it cannot reach.

P3. Attention is the budget, and noise spends it into misses. Past 20 to 30% of alerts that lead to no action, people stop reading them (Bessey et al. 2010, [doi:10.1145/1646353.1646374](https://doi.org/10.1145/1646353.1646374)); a code review check aims under 10% (Sadowski et al. 2018, [doi:10.1145/3188720](https://doi.org/10.1145/3188720)). False alarms hurt human performance more than misses (Dixon et al. 2007, [doi:10.1518/001872007X215656](https://doi.org/10.1518/001872007X215656)), and rubber-stamp reviews go with defects (McIntosh et al. 2014, [doi:10.1145/2597073.2597076](https://doi.org/10.1145/2597073.2597076)). A drift accepted unread is a postponed miss: the quantity to raise is coverage times the chance a drift is read.

P4. The person places the decision; the tool covers what can change it from there. A decision is a unit of design that need not match a function (Parnas 1972, [doi:10.1145/361598.361623](https://doi.org/10.1145/361598.361623)), and only a person can say where it lives. A marker is that claim; review judges the claim, the pin covers its closure.

P5. Read coarse syntactic units by name, and state the rest. Coarse dependency tracking beats fine resolution on both errors at once: class level gave 0.2% misses and 33% noise, method level 10.6% and 55.7% (Legunsen et al. 2016, [doi:10.1145/2950290.2950361](https://doi.org/10.1145/2950290.2950361)); the most basic call graph gives the best trade-off (Musco et al. 2017, [doi:10.1007/s11219-016-9332-8](https://doi.org/10.1007/s11219-016-9332-8)). These figures come from test selection and impact prediction, an analogy for pins rather than a measure of them. What syntax cannot see is a stated, measured limit (Livshits et al. 2015, [doi:10.1145/2644805](https://doi.org/10.1145/2644805)).

P6. Check at the change, by content. Code and its prose move in the same revision or not at all (Fluri et al. 2007, [doi:10.1109/WCRE.2007.21](https://doi.org/10.1109/WCRE.2007.21)). A pin is a verifying trace, the digest of what it read, and normalisation is its early cutoff (Mokhov et al. 2018, [doi:10.1145/3236774](https://doi.org/10.1145/3236774)).

## Consequences

A pin reads the span, the code before it in its unit, the bodies it calls by name, and the law text.

Noise stands at two to seven times the budget of P3, so removing noise outranks reading more: a widening must bring drifts that are mostly warranted.

A mechanical warning speaks only of what a pin reads; a judgement of where a decision lives belongs to review, which reads the law (P3, P4).

A rule change passes an admission test on replayed history with judged drifts: a narrowing loses no warranted drift and removes noise; a widening closes misses with added drifts that are mostly warranted. No rule change of this cycle passed it, and none shipped. New grammars read new file kinds and are held by regression tests, not by replay.

## Measured

- Noise: 51% of the drifts of 93 replayed commits, 70% of 60 drifts drawn blind from 113 others; drifts caused by the code before the span or by a callee were 65 to 93% noise, those caused by the law text mostly warranted.
- Misses: 31 of 79 sampled pins missed deciding code, 23 of them through marker placement.
- P6: 88 to 91% of commits that change a law's text also change its marked code, and 62 to 66% of commits that change marked code also change its law's text, with spans approximated by indentation.
- P3: re-pins ride with their change, often several per minute: accepts in batch, which P3 counts as postponed misses, and the reason noise comes first.
- P5 held under test: reading the code before a span as a slice by name cut 0.6% of those bytes and removed no judged noise, since the noise there is new guards and exits, calls made for their effect, rebinding, and edits inside the span's own statement, which only meaning could dismiss. The whole prefix stays.
- P3 and P5 held under test for the call graph: following a method called on a value to the one project method of its name added 206 drifts on replay, 28 of 30 judged noise; following explicit Rust paths past the directory cone added 346, 25 of 30 judged noise, while closing 2 judged misses. Neither entered. Cutting other laws' spans out of followed bodies removed no judged noise and drifted callers whenever a marker was placed in a shared helper; it did not enter either. A person extends a read where it decides with a follow mark.

## Laws, by premise

- P1: [q3ckz9sm8](grammar.md#q3ckz9sm8) [wqhsnrn8a](grammar.md#wqhsnrn8a) [s6aqqwvmc](grammar.md#s6aqqwvmc) [nk4k8tqpr](identity.md#nk4k8tqpr) [h36xkjqaa](identity.md#h36xkjqaa) [cmx8g7zp2](identity.md#cmx8g7zp2) [b73qzqyt9](identity.md#b73qzqyt9) [zrj8yeg6g](lifecycle.md#zrj8yeg6g) [jnxf0eakp](lifecycle.md#jnxf0eakp) [v9apefaqs](authoring.md#v9apefaqs) [jhee7aqvb](grammar.md#jhee7aqvb) [nth5nbchz](grammar.md#nth5nbchz) [mwneg21bd](markers.md#mwneg21bd) [s4rc762ft](identity.md#s4rc762ft) [c5watr20f](identity.md#c5watr20f) [mstqr8xqs](lifecycle.md#mstqr8xqs) [vw7bmw3s3](lifecycle.md#vw7bmw3s3) [pxmeee9ra](lifecycle.md#pxmeee9ra) [t4mm4dk9z](lifecycle.md#t4mm4dk9z) [p9e62dtvr](lifecycle.md#p9e62dtvr) [kf718b2g7](cli.md#kf718b2g7).
- P2 and P5: [d1bc2zca5](contract.md#d1bc2zca5) [kv22y3ap6](contract.md#kv22y3ap6) [m6v1vwnh0](contract.md#m6v1vwnh0) [pyw49tg9j](contract/names.md#pyw49tg9j) [jncrstyg1](contract/names.md#jncrstyg1) [k6rfj5k37](contract/normalisation.md#k6rfj5k37) [kwxna1ebv](projects.md#kwxna1ebv), and the stated limits.
- P3: [wwam5ewba](cli/check.md#wwam5ewba) [cd5y5pa34](cli/check.md#cd5y5pa34) [j7vy53sbp](cli/check.md#j7vy53sbp) [x6knpe5fd](diff.md#x6knpe5fd) [yjrm4q97t](diff.md#yjrm4q97t) [z0xqn70bp](cli.md#z0xqn70bp) [gtp41g8tf](diff.md#gtp41g8tf) [k40z0sght](cli.md#k40z0sght) [bx4hdwv3s](cli.md#bx4hdwv3s) [a432vkc9m](cli.md#a432vkc9m) [ht00zbbhg](authoring.md#ht00zbbhg) [t0jfkh0n1](diff.md#t0jfkh0n1).
- P4: [xs2e8kj86](contract/markers.md#xs2e8kj86) [rr512n5e2](contract.md#rr512n5e2) [wy8jqnvbm](lifecycle.md#wy8jqnvbm) [cheh1xt61](projects.md#cheh1xt61) [hr2j2031z](authoring.md#hr2j2031z) [pdjjwdpt2](harness.md#pdjjwdpt2) [zz2kta2ax](harness.md#zz2kta2ax).
- P6: [kehczgymw](git.md#kehczgymw) [rwvvdms6f](git.md#rwvvdms6f) [dveb6b5vj](git.md#dveb6b5vj) [f46qcnawn](compare.md#f46qcnawn) [j44p1s9z8](compare.md#j44p1s9z8) [jed5hb8sa](cli.md#jed5hb8sa) [xnsbksxv6](identity.md#xnsbksxv6) [faq86xmas](cache.md#faq86xmas) [k2xswz12t](git.md#k2xswz12t) [dfkjbzska](git.md#dfkjbzska) [fcknw57x1](git.md#fcknw57x1) [n4fbh9vd4](diff.md#n4fbh9vd4) [cme63msgx](diff.md#cme63msgx) [pga7yfvm9](git.md#pga7yfvm9).
- Operational constraints, which the theory does not decide:
  - identity form: [n71fgy5xw](identity.md#n71fgy5xw) [eh0rt4jyr](authoring.md#eh0rt4jyr) [fxas3vhge](authoring.md#fxas3vhge);
  - projects: [r4dndth75](projects.md#r4dndth75) [r40mp2y8s](projects.md#r40mp2y8s) [as48vtffh](projects.md#as48vtffh) [szrkbrw70](projects.md#szrkbrw70) [x2btw6k6f](projects.md#x2btw6k6f) [y0gymc763](projects.md#y0gymc763) [v8b14v6pn](projects.md#v8b14v6pn) [egfcsmhyg](projects.md#egfcsmhyg) [jysxdrpj5](projects.md#jysxdrpj5) [z75jh6fxe](projects.md#z75jh6fxe) [ave4h4m3g](projects.md#ave4h4m3g);
  - command line: [smn8drkh4](cli.md#smn8drkh4) [xn501ngys](cli.md#xn501ngys) [j3m715h92](dev-mode.md#j3m715h92) [z50y8eyxx](dev-mode.md#z50y8eyxx) [gbcb9abtz](cli/check.md#gbcb9abtz) [awnw08yp4](cli/check.md#awnw08yp4) [j38jtk0t2](cli.md#j38jtk0t2) [dvd9ggj68](grammar.md#dvd9ggj68) [n5tk6t1rx](lifecycle.md#n5tk6t1rx) [v0nc7pmm7](cli.md#v0nc7pmm7);
  - distribution: [g24nqa18j](cli.md#g24nqa18j) [nfzrg1qsg](cli.md#nfzrg1qsg) [qeka6zh48](eject.md#qeka6zh48) [vz45j4qce](dev-mode.md#vz45j4qce);
  - harness: [yymjgaqr0](harness.md#yymjgaqr0) [k3v7hb6mk](harness.md#k3v7hb6mk) [xyd17m6cv](harness.md#xyd17m6cv) [ymabg4gp6](harness.md#ymabg4gp6) [hqv22s05t](harness.md#hqv22s05t) [gyhzk1qye](git.md#gyhzk1qye) [fgbh1bkcj](git.md#fgbh1bkcj).
