<?php

declare(strict_types=1);

class ClassNameLiteral
{
    public function same(): void
    {
        // @mago-expect analysis:redundant-comparison,redundant-condition
        if (self::class === ClassNameLiteral::class) {
            echo 'same';
        }

        if (static::class === ClassNameLiteral::class) {
            echo 'maybe a subclass';
        }

        // @mago-expect analysis:redundant-comparison,impossible-condition
        if (self::class !== 'ClassNameLiteral') {
            echo 'never';
        }
    }
}
