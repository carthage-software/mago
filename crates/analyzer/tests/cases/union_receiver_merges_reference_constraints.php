<?php

declare(strict_types=1);

interface UnionReferenceIntParser
{
    public function parse(string $input, null|int &$result): bool;
}

interface UnionReferenceStringParser
{
    public function parse(string $input, null|string &$result): bool;
}

function union_receiver_merges_reference_constraints(
    UnionReferenceIntParser|UnionReferenceStringParser $parser,
    string $input,
): string {
    $result = null;
    if ($parser->parse($input, $result) && $result !== null) {
        return (string) $result;
    }

    // @mago-expect analysis:reference-constraint-violation
    $result = [];

    return '';
}
