# BIP 360 Test Vectors (Spending)

Source: `https://github.com/bitcoin/bips`, commit `c1adae92e056679a24d0849d46a9909e5f3cbf93`, folder `bip-0360/ref-impl/common/tests/data/`.

File (unchanged from upstream):

- `p2mr_spending.json` (SHA-256 `99f1e3eaf672f1b19370503ac037edd191a54d95692a3aa67e0dc552794ed49e`)

## License

BIP 360 is licensed under the 3-clause BSD license:

```text
Copyright (c) the authors of BIP 360

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its contributors
   may be used to endorse or promote products derived from this software without
   specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND
ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

## Vectors not fully checked

- `scriptPathSpending[0]` input 2 (`txinIndex` 2): annex: rejected on purpose (`p2mr_sighash` takes no annex, `verify_p2mr_input` returns `AnnexUnsupported`, and the expected witness has a 4th annex element).
- `scriptPathSpending[0]` input 4 (`txinIndex` 4, `leafVersion` `250` / `0xfa`): other leaf version: rejected on purpose (`verify_p2mr_commitment` returns `None`, `verify_p2mr_input` returns `InvalidCommitment`, and no signature or `sigHash` exists).
- `scriptPathSpending[0]` input 5 (`txinIndex` 5, depth 128): checked partly: commitment, signature hash and spend; the tree is not rebuilt, because its 128 `OP_TRUE` leaves are not `mr()` leaves.
- `scriptPathSpending[2]` input 0 (`txinIndex` 0, `leafVersion` `250` / `0xfa`): other leaf version: rejected on purpose (`verify_p2mr_commitment` returns `None`, `verify_p2mr_input` returns `InvalidCommitment`, and no signature or `sigHash` exists).
