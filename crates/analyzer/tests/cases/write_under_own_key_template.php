<?php

declare(strict_types=1);

/**
 * @template K
 * @template V
 *
 * @param array<K, V> $values
 * @param K $key
 * @param V $value
 *
 * @return array<K, V>
 */
function write_under_own_key_template(array $values, mixed $key, mixed $value): array
{
    $values[$key] = $value;

    return $values;
}

/**
 * @template K
 */
final class WriteUnderOwnKeyTemplateCounts
{
    /**
     * @var array<K, int>
     */
    private array $counts = [];

    /**
     * @param K $key
     */
    public function bump(mixed $key): void
    {
        $this->counts[$key] = 1;
    }
}

/**
 * @template K
 *
 * @param K $key
 */
function write_under_own_key_template_fresh(mixed $key): void
{
    $values = [];
    // @mago-expect analysis:mixed-array-index
    $values[$key] = 1;
}
