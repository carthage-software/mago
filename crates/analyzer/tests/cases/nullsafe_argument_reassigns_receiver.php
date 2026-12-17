<?php

declare(strict_types=1);

final class NullsafeArgumentNode
{
    public int $value = 1;

    public function echo(int $value): int
    {
        return $value;
    }
}

function nullsafe_clear(null|NullsafeArgumentNode &$node): int
{
    $node = null;

    return 3;
}

function nullsafe_argument_clears_receiver(null|NullsafeArgumentNode $node): int
{
    if (($node?->echo(nullsafe_clear($node)) === 3) === true) {
        // @mago-expect analysis:possibly-null-property-access,nullable-return-statement,invalid-return-statement
        return $node->value;
    }

    return 0;
}

function nullsafe_argument_reads_receiver(null|NullsafeArgumentNode $node): int
{
    if ($node?->echo($node->value) === 3) {
        return $node->value;
    }

    return 0;
}
