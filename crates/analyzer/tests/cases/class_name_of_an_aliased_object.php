<?php

declare(strict_types=1);

final class FinalClassNameLiteral {}

class_alias(FinalClassNameLiteral::class, 'FinalClassNameAlias');

function class_name_of_an_alias(FinalClassNameAlias $value): void
{
    \Mago\confirm($value::class, 'class-string(\'FinalClassNameLiteral\')');
}

function class_name_written_in_lowercase(finalclassnameliteral $value): void
{
    \Mago\confirm($value::class, 'class-string(\'FinalClassNameLiteral\')');

    if (finalclassnameliteral::class === FinalClassNameLiteral::class) {
        echo 'never';
    }
}
