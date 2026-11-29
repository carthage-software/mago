<?php

declare(strict_types=1);

final readonly class Stats
{
    public function __construct(
        public float $mean,
    ) {}
}

final readonly class Result
{
    /**
     * @param array{mdape: Stats, mape: Stats, bias: Stats} $stats
     * @param array{mdape: Stats, mape?: Stats} $partial
     */
    public function __construct(
        public array $stats,
        public array $partial,
    ) {}
}

/**
 * @return array<string, float>
 */
function delta(Result $a, Result $b): array
{
    $delta = [];
    foreach (['mdape', 'mape', 'bias'] as $key) {
        $delta[$key] = $b->stats[$key]->mean - $a->stats[$key]->mean;
    }

    return $delta;
}

/**
 * @param 'mdape'|'mape' $key
 */
function optional_key(Result $result, string $key): null|Stats
{
    return $result->partial[$key];
}

function any_key(Result $result, string $key): null|Stats
{
    return $result->stats[$key];
}
