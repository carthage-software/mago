<?php

declare(strict_types=1);

final class StoredFloatInvoice
{
    public float $total = 0.0;
    public float|int $either = 0.0;
    public null|float $discount = null;
    public static float $sum = 0.0;
}

/** @param float $value */
function stored_float_takes_float(float $value): void
{
    echo $value;
}

function float_property_assignment_has_the_stored_value(StoredFloatInvoice $invoice, int $int, ?int $nullable): void
{
    $total = $invoice->total = $int;
    if ($total === 5.0) {
        echo 'five';
    }

    stored_float_takes_float(StoredFloatInvoice::$sum = $int);
    stored_float_takes_float($first = $second = $invoice->total = $int);
    stored_float_takes_float($first);
    stored_float_takes_float($second);

    $discount = $invoice->discount = $nullable;
    if ($discount !== null) {
        stored_float_takes_float($discount);
    }

    $either = $invoice->either = $int;
    if ($either === 5) {
        echo 'int';
    }
}
