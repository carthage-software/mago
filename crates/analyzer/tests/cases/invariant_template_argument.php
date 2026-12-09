<?php

declare(strict_types=1);

/**
 * @template T
 */
interface InvariantTemplateArgumentBox
{
    /**
     * @return T
     */
    public function get(): mixed;
}

/**
 * @implements InvariantTemplateArgumentBox<invariant int>
 */
final class InvariantTemplateArgumentIntBox implements InvariantTemplateArgumentBox
{
    public function get(): int
    {
        return 1;
    }
}
