from karyo.creature import Session

session = Session()
ann = session.writer("ann")
costs = session.writer("ann/costs")
ann.write("note", text="moved the fern")
costs.write("cost", dollars=0.01)
session.commit()

for row in session.rows():
    print(row["row"], row["writer"], row["type"])
