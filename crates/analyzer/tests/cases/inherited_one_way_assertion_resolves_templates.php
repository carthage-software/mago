<?php

declare(strict_types=1);

final class Stage
{
    public string $name = '';
}

/**
 * @template T
 */
interface Encoder
{
    /**
     * @psalm-assert-if-true =T $value
     */
    public function canEncode(mixed $value): bool;

    /**
     * @psalm-assert-if-true T $value
     */
    public function isExactly(mixed $value): bool;
}

/**
 * @implements Encoder<Stage>
 */
final class StageEncoder implements Encoder
{
    public function canEncode(mixed $value): bool
    {
        return $value instanceof Stage;
    }

    public function isExactly(mixed $value): bool
    {
        return $value instanceof Stage;
    }

    public function encode(mixed $value): string
    {
        if (! $this->canEncode($value)) {
            return '';
        }

        return $value->name;
    }

    public function encodeExactly(mixed $value): string
    {
        if (! $this->isExactly($value)) {
            return '';
        }

        return $value->name;
    }
}
