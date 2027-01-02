<?php

declare(strict_types=1);

final class Invoice extends SimpleXMLElement {}

function total_of_an_invoice(SimpleXMLElement $xml, Invoice $invoice): void
{
    \Mago\confirm($xml->price + 1, 'float|int');
    \Mago\confirm(2 * $xml->price, 'float|int');
    \Mago\confirm($xml->price - $invoice->price, 'float|int');
    \Mago\confirm($xml->item->price / 2, 'float|int');
    \Mago\confirm($xml->price % 2, 'int');
    \Mago\confirm($xml->price | 4, 'int');
    \Mago\confirm(-$xml->price, 'float|int');
    \Mago\confirm(+$xml->price, 'float|int');

    $xml->price += 2;

    $count = $xml->count;
    $count++;
    \Mago\confirm($count, 'float|int');

    $left = $xml->left;
    --$left;
    \Mago\confirm($left, 'float|int|null');
}

function add_a_list_to_an_element(SimpleXMLElement $xml): void
{
    // @mago-expect analysis:invalid-operand
    // @mago-expect analysis:mixed-assignment
    $sum = $xml->price + [1];
    unset($sum);
}
