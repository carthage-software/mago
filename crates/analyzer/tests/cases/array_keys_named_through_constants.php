<?php

declare(strict_types=1);

final class Page {}

final class Keys
{
    public const PAGE = Page::class;
    public const ALIAS = self::PAGE;
    public const ONE = Values::ONE;
}

final class Values
{
    public const ONE = 'one';
    public const MAP = [Keys::PAGE => 1, Keys::ONE => 2];
    public const SECOND = [Keys::ALIAS => 3];
}

\Mago\confirm(Values::MAP, "array{'Page': int(1), 'one': int(2)}");
\Mago\confirm(Values::SECOND, "array{'Page': int(3)}");
\Mago\confirm(Values::MAP[Page::class], 'int(1)');
\Mago\confirm(Values::MAP['one'], 'int(2)');
