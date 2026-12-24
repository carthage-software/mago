<?php

declare(strict_types=1);

final class ConstantCoalesceReader
{
    // @mago-expect analysis:redundant-null-coalesce
    public const VALUE = ConstantCoalesceSource::TWO ?? 'unused';
}

final class ConstantCoalesceSource
{
    public const TWO = 2;
}

function constant_coalesce_of_other_class_constant(): int|string
{
    return ConstantCoalesceReader::VALUE;
}
