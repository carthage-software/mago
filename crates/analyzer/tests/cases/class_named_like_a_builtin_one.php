<?php

declare(strict_types=1);

final class Collator
{
    public function compare(string $a, string $b): int
    {
        return $a <=> $b;
    }
}

final class Normalizer
{
    public function normalize(string $string): string
    {
        return $string;
    }
}

function compare_and_normalize(): void
{
    echo (new Collator())->compare('a', 'b');

    $normalizer = new Normalizer();
    echo $normalizer->normalize('a');
    $normalizer->isNormalized('a'); // @mago-expect analysis:non-existent-method
    Normalizer::isNormalized('a'); // @mago-expect analysis:non-existent-method
}
