<?php

declare(strict_types=1);

final class FloatPropertyInvoice
{
    public float $total = 0.0;
}

/** @param 0.0 $value */
function float_property_takes_zero(float $value): void
{
    echo $value;
}

function float_property_takes_float(float $value): void
{
    echo $value;
}

function float_property_assignments(FloatPropertyInvoice $invoice, int $amount): void
{
    $invoice->total = 0;
    float_property_takes_zero($invoice->total);

    $invoice->total = $amount;
    float_property_takes_float($invoice->total);
}
