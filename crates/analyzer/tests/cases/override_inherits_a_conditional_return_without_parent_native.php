<?php

declare(strict_types=1);

interface Locator
{
    /**
     * @template T of bool
     *
     * @param T $first
     *
     * @return (T is true ? string : list<string>)
     */
    public function templated(bool $first = true);

    /**
     * @return ($first is true ? string : list<string>)
     */
    public function byParameter(bool $first = true);
}

final class ArrayLocator implements Locator
{
    public function templated(bool $first = true): string|array
    {
        return $first ? 'a' : ['a'];
    }

    public function byParameter(bool $first = true): string|array
    {
        return $first ? 'a' : ['a'];
    }
}

/**
 * @return list<string>
 */
function all(ArrayLocator $locator): array
{
    return [...$locator->templated(false), ...$locator->byParameter(false)];
}

function first(ArrayLocator $locator): string
{
    return $locator->templated(true) . $locator->byParameter(true);
}
