<?php

enum Suit
{
    case Hearts;
    case Spades;
}

final class O {}

/**
 * @template T of Suit
 * @param T $template
 *
 * @mago-ignore analysis:false-operand,null-operand,redundant-comparison,redundant-type-comparison,redundant-condition-given-docblock-type
 */
function compare(Suit $suit, bool $bool, Suit|O $object, mixed $template): void
{
    \Mago\confirm(Suit::Hearts > false, 'true');
    \Mago\confirm(false <= $suit, 'true');
    \Mago\confirm($suit > true, 'bool');
    \Mago\confirm($suit < $bool, 'bool');
    \Mago\confirm(false < $object, 'true');
    \Mago\confirm(false < $template, 'true');
    \Mago\confirm(null < $suit, 'true');
    \Mago\confirm(false <=> $suit, 'int(-1)');
    \Mago\confirm($suit <=> true, 'int(-1)|int(0)|int(1)');
    \Mago\confirm(false <=> $object, 'int(-1)');
}
