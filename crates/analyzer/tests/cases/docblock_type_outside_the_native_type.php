<?php

declare(strict_types=1);

namespace DocblockTypeOutsideTheNativeType;

interface Named
{
    /** @return int */
    public function name(): string; // @mago-expect analysis:docblock-type-mismatch
}

final class Query
{
    /** @var int */
    // @mago-expect analysis:docblock-type-mismatch
    public const string KIND = 'a';

    /** @var list<int> */
    // @mago-expect analysis:docblock-type-mismatch
    public string $title = 'a';

    /** @var string */
    // @mago-expect analysis:docblock-type-mismatch
    public ?int $count = null;

    /** @return bool */
    public function itself(): self // @mago-expect analysis:docblock-type-mismatch
    {
        return $this;
    }

    /** @return int */
    public function text(): string // @mago-expect analysis:docblock-type-mismatch
    {
        return 'a';
    }

    /** @return Query */
    public function either(): int|string // @mago-expect analysis:docblock-type-mismatch
    {
        return 1;
    }

    /** @return void */
    public function terminate(): bool // @mago-expect analysis:docblock-type-mismatch
    {
        return true;
    }

    /** @return void */
    public function find(): ?int // @mago-expect analysis:docblock-type-mismatch
    {
        return null;
    }

    /** @return void */
    public function leave(): never // @mago-expect analysis:docblock-type-mismatch
    {
        exit();
    }
}

/** @param int $value */
function scale(float $value): float // @mago-expect analysis:docblock-type-mismatch
{
    \Mago\confirm($value, 'float');

    return $value;
}

/** @param string $value */
function optional(?int $value): void // @mago-expect analysis:docblock-type-mismatch
{
    \Mago\confirm($value, 'int|null');
}

/** @param E_ERROR|E_WARNING $level */
function level(?int $level): void
{
    \Mago\confirm($level, 'int(1)|int(2)|null');
}

function reads(Query $query, Named $named): int
{
    \Mago\confirm(Query::KIND, "string('a')");
    \Mago\confirm($query->title, 'string');
    \Mago\confirm($query->count, 'int|null');
    \Mago\confirm($query->itself()->text(), 'string');
    \Mago\confirm($query->either(), 'int|string');
    \Mago\confirm($query->terminate(), 'bool');
    \Mago\confirm($query->find(), 'int|null');
    \Mago\confirm($named->name(), 'string');

    $query->title = 'b';
    $query->count = 1;
    optional(1);
    scale(1.5);

    $query->leave();
}
