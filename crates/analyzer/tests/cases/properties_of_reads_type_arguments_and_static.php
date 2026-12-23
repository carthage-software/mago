<?php

declare(strict_types=1);

/**
 * @template T
 */
final class PropertiesOfReadsBox
{
    /** @var T */
    public mixed $value = null;
}

/**
 * @param properties-of<PropertiesOfReadsBox<int>> $properties
 */
function properties_of_reads_type_arguments(array $properties): int
{
    return $properties['value'];
}

class PropertiesOfReadsParent
{
    public const KEYS = ['a' => 1];

    /** @var key-of<static::KEYS> */
    public string $key = 'a';
}

final class PropertiesOfReadsChild extends PropertiesOfReadsParent
{
    public const KEYS = ['b' => 1];
}

/**
 * @return properties-of<PropertiesOfReadsChild>
 */
function properties_of_reads_static(PropertiesOfReadsChild $child): array
{
    return ['key' => $child->key];
}
