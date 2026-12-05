use std::fmt::{self, Display, Formatter};

use crate::instruction::{Address, Instruction, InstructionBuilder, Operation};

pub struct Call {
    pub destination: u16,
    pub callee: Address,
    pub argument_count: u16,
}

impl From<Instruction> for Call {
    fn from(instruction: Instruction) -> Self {
        Call {
            destination: instruction.a_field() as u16,
            callee: instruction.b_address(),
            argument_count: instruction.c_field() as u16,
        }
    }
}

impl From<Call> for Instruction {
    fn from(call: Call) -> Self {
        let Call {
            destination,
            callee,
            argument_count,
        } = call;

        InstructionBuilder::new(Operation::CALL)
            .a_field(destination)
            .b_address(callee)
            .c_field(argument_count)
            .build()
    }
}

impl Display for Call {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        let Call {
            destination,
            callee,
            argument_count,
        } = *self;

        if destination != u16::MAX {
            write!(f, "reg_{destination} = {callee}")?;
        }

        match argument_count {
            0 => write!(f, "()"),
            1 => write!(f, "(reg_{destination})"),
            _ => write!(
                f,
                "(reg_{destination}..reg_{})",
                destination + argument_count
            ),
        }
    }
}
